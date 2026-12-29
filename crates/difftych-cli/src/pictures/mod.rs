//! `difftych pictures`: draws the pages of two PDFs with the levels as brightness.

mod image;
mod look;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use difftych_core::{Comparison, Plan, Sides};
use difftych_light::{Mask, Pixels, shine};
use serde::Serialize;

use crate::compare::{self, Side};
use crate::only::Only;
use crate::watch::Watch;
use crate::{Failure, Format, Layout, Pictures};
use image::Image;
use look::{Drawn, Light};

/// Between two pages in one picture, in pt.
const GAP: f32 = 12.0;
/// What drawing a pair takes at most for each pixel of one side, measured with all layouts and formats.
const BYTES: f32 = 24.0;

/// What is written to standard output: the spec `pictures`.
#[derive(Serialize)]
struct Answer {
    format: &'static str,
    version: u32,
    dpi: f32,
    pictures: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    before: Option<usize>,
    after: Option<usize>,
    /// Whether the levels are drawn.
    levels: bool,
    light: Lights,
    /// Width and height of the picture of one side.
    size: [usize; 2],
    files: Files,
}

/// A side is missing for an added or a removed page.
#[derive(Serialize)]
struct Lights {
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<Light>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after: Option<Light>,
}

/// Names in the folder.
#[derive(Serialize, Default)]
struct Files {
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    both: Option<String>,
}

pub fn run(arguments: &Pictures, watch: &Watch) -> Result<(), Failure> {
    let before = Side::open(&arguments.compare.before, watch)?;
    let after = Side::open(&arguments.compare.after, watch)?;
    let sides = Sides { before: &before, after: &after };
    let drawn = drawn(arguments, sides, watch)?;
    std::fs::create_dir_all(&arguments.to)
        .map_err(|error| Failure::Work(format!("{}: {error}", arguments.to.display())))?;
    watch.work(format!("drawing {} and {}", before.path.display(), after.path.display()));
    watch.go_on();
    let most = drawn.iter().map(|pair| memory(sizes(pair, sides), arguments.dpi)).max().unwrap_or_default();
    let draw = |pair: &Drawn| {
        let entry = draw(pair, arguments, sides);
        watch.go_on();
        entry
    };
    let pictures = all(&drawn, watch.at_once(most), draw).map_err(Failure::Work)?;
    compare::write(&Answer { format: "difftych-pictures", version: 1, dpi: arguments.dpi, pictures }, watch)
}

/// The pairs to draw. When pairs are named and the comparison fails, they are still drawn, plain.
fn drawn(arguments: &Pictures, sides: Sides<&Side<'_>>, watch: &Watch) -> Result<Vec<Drawn>, Failure> {
    let settings = compare::settings(&arguments.compare, sides.before, sides.after)?;
    let mut pairs: Vec<_> = arguments.compare.pair.iter().flat_map(|pairs| pairs.each()).collect();
    pairs.sort_by_key(|[before, after]| (*after, *before));
    pairs.dedup();
    let plain = || pairs.iter().map(|[before, after]| Drawn::plain(*before, *after)).collect();
    if arguments.plain && !pairs.is_empty() {
        return Ok(plain());
    }
    let plan = Plan::new(&sides.before.overview, &sides.after.overview, &settings);
    let (mut old, mut no_old) = sides.before.read_what_can_be(&plan.to_read().before);
    let (mut new, mut no_new) = sides.after.read_what_can_be(&plan.to_read().after);
    let more = plan.also_to_read(&old, &new);
    let (also_old, also_no_old) = sides.before.read_what_can_be(&more.before);
    let (also_new, also_no_new) = sides.after.read_what_can_be(&more.after);
    (old.extend(also_old), new.extend(also_new));
    (no_old.extend(also_no_old), no_new.extend(also_no_new));
    let failures: Vec<&String> = no_old.values().chain(no_new.values()).collect();
    if let (Some(message), true) = (failures.first(), pairs.is_empty()) {
        // Which pages belong together is not known then.
        return Err(Failure::Work((*message).clone()));
    }
    for message in failures {
        eprintln!("difftych: {message}");
    }
    watch.work(compare::names(sides.before, sides.after));
    let compared: Result<Comparison, _> = catch_unwind(AssertUnwindSafe(|| plan.compare(&old, &new)));
    let numbers = |pages: &BTreeMap<usize, String>| pages.keys().map(|page| page + 1).collect();
    let mut drawn = match compared {
        Ok(comparison) if pairs.is_empty() => look::listed(&comparison),
        Ok(comparison) => {
            let unreadable = Sides { before: numbers(&no_old), after: numbers(&no_new) };
            look::named(&pairs, &comparison, &unreadable)
        }
        Err(_) if pairs.is_empty() => return Err(Failure::Work("the comparison failed".into())),
        Err(_) => {
            eprintln!("difftych: the comparison failed, the pictures are plain");
            plain()
        }
    };
    if arguments.plain {
        drawn.iter_mut().for_each(|pair| pair.levels = None);
    }
    let only = Only::new(&arguments.compare);
    drawn.retain(|pair| only.holds(pair.before, pair.after));
    Ok(drawn)
}

/// Runs `work` on all pairs, at most `at_once` at a time, and keeps their order. Of several failures the
/// first in that order counts.
fn all<T: Send>(
    pairs: &[Drawn],
    at_once: usize,
    work: impl Fn(&Drawn) -> Result<T, String> + Sync,
) -> Result<Vec<T>, String> {
    let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
    let done = Mutex::new(BTreeMap::new());
    let threads = thread::available_parallelism().map_or(1, usize::from).min(pairs.len()).min(at_once);
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while !failed.load(Ordering::Relaxed) {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(pair) = pairs.get(i) else { break };
                    let result = work(pair);
                    failed.fetch_or(result.is_err(), Ordering::Relaxed);
                    done.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(i, result);
                }
            });
        }
    });
    done.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner).into_values().collect()
}

fn draw(pair: &Drawn, arguments: &Pictures, sides: Sides<&Side<'_>>) -> Result<Entry, String> {
    let scale = arguments.dpi / 72.0;
    let sizes = sizes(pair, sides);
    fits(sizes, arguments)?;
    let masks = pair.masks(sizes);
    let before = pair.before.map(|page| draw_page(page, sides.before, masks.before, scale));
    let after = pair.after.map(|page| draw_page(page, sides.after, masks.after, scale));
    let (before, after) = (before.transpose()?, after.transpose()?);
    let light = Lights {
        before: before.as_ref().map(|(_, light)| *light),
        after: after.as_ref().map(|(_, light)| *light),
    };
    let both = [&before, &after].map(|side| side.as_ref().map(|(image, _)| image));
    let longest = |length: fn(&Image) -> usize| both.iter().flatten().map(|side| length(side)).max();
    let size = [longest(|side| side.width).unwrap_or(1), longest(|side| side.height).unwrap_or(1)];
    let save = |side: &str, image: Image| {
        let extension = match arguments.format {
            Format::Webp => "webp",
            Format::Png => "png",
        };
        let number = |page: Option<usize>| page.unwrap_or(0);
        let name = format!("{}-{}-{side}.{extension}", number(pair.before), number(pair.after));
        image.save(&Path::new(&arguments.to).join(&name), arguments.format).map(|()| name)
    };
    let mut files = Files::default();
    if arguments.layout != Layout::Both {
        let alone = |name: &str, image: Option<&Image>| {
            image.map(|image| save(name, Image::row(&[Some(image)], size, 0))).transpose()
        };
        files.before = alone("before", both[0])?;
        files.after = alone("after", both[1])?;
    }
    if arguments.layout != Layout::Sides {
        files.both = Some(save("both", Image::row(&both, size, (GAP * scale).round() as usize))?);
    }
    Ok(Entry { before: pair.before, after: pair.after, levels: pair.levels.is_some(), light, size, files })
}

/// The sizes of both pages in pt, 0 for a missing one.
fn sizes(pair: &Drawn, sides: Sides<&Side<'_>>) -> Sides<[f32; 2]> {
    let size = |page: Option<usize>, side: &Side<'_>| {
        page.map_or([0.0; 2], |page| side.overview.document.pages[page - 1].size)
    };
    Sides { before: size(pair.before, sides.before), after: size(pair.after, sides.after) }
}

/// Width and height in pt of the place for each side.
fn place(Sides { before, after }: Sides<[f32; 2]>) -> [f32; 2] {
    [0, 1].map(|i| before[i].max(after[i]))
}

/// About how many bytes it takes to draw a pair.
fn memory(sizes: Sides<[f32; 2]>, dpi: f32) -> usize {
    let [width, height] = place(sizes).map(|length| length * dpi / 72.0);
    (width * height * BYTES) as usize
}

/// Refuses a pair whose picture is too large, also for its format, before the long work of drawing it.
fn fits(sizes: Sides<[f32; 2]>, arguments: &Pictures) -> Result<(), String> {
    let scale = arguments.dpi / 72.0;
    let [width, height] = place(sizes);
    image::can_be_drawn([width * scale, height * scale])?;
    let width = if arguments.layout == Layout::Sides { width } else { 2.0 * width + GAP };
    image::fits([width, height].map(|length| (length * scale) as usize), arguments.format)
}

/// A page from 1, dimmed by its mask unless there is a reason not to.
fn draw_page(
    page: usize,
    side: &Side<'_>,
    mask: Result<Mask, Light>,
    scale: f32,
) -> Result<(Image, Light), String> {
    let picture = side.pdf.picture(page - 1, scale);
    let name = || format!("{}, page {page}", side.path.display());
    let picture = picture.map_err(|error| format!("{}: {error}", name()))?;
    for problem in &picture.problems {
        eprintln!("difftych: {}: {problem}", name());
    }
    let mut image = Image::from(picture);
    let light = match mask {
        Ok(mask) => {
            shine(&mut Pixels { width: image.width, data: &mut image.pixels }, &mask, scale);
            Light::Dimmed
        }
        Err(reason) => reason,
    };
    Ok((image, light))
}
