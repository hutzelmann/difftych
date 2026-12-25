//! Which pages meet, on made-up documents: long ones, and random edits whose truth is known.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use difftych_core::{Comparison, Overview, Pages, Plan, Settings, Status};
use difftych_model::{
    Blend, Color, Content, Digest, Document, Drawing, Element, FillRule, Glyph, Hasher, Mode, Outline, Page,
    PageInfo, Paint, Point, Rect, Rotation, Text, words,
};

/// A page with a title and lines of text; each word is one glyph. Lines that start with "!" are red.
fn page(lines: &[String]) -> Page {
    let mut drawing = Drawing::new(Rect::new(0.0, 0.0, 400.0, 300.0));
    for (row, line) in lines.iter().enumerate() {
        let size = if row == 0 { 14.0 } else { 10.0 };
        let (line, color) = match line.strip_prefix('!') {
            Some(line) => (line, [255, 0, 0, 255]),
            None => (line.as_str(), [0, 0, 0, 255]),
        };
        for (column, word) in line.split(' ').enumerate().filter(|(_, word)| !word.is_empty()) {
            let (x, y) = (20.0 + 60.0 * column as f32, 30.0 + 15.0 * row as f32);
            let mut look = Hasher::default();
            look.bytes(word.as_bytes());
            let outline = Outline {
                digest: look.finish(),
                ink: Some(Rect::new(0.0, 0.0, 3.0, 0.7)),
                font: None,
                drawing: None,
            };
            let glyph = Glyph {
                outline: Arc::new(outline),
                matrix: [size, 0.0, 0.0, -size],
                origin: Point::new(x, y),
                end: Point::new(x + 3.0 * size, y),
                size,
                text: Text::String(word.into()),
                mode: Mode::Fill(FillRule::NonZero),
            };
            drawing.elements.push(Element {
                content: Content::Glyph(glyph),
                paint: Some(Paint::Color(Color(color))),
                blend: Blend::Normal,
                mask: None,
                ink: Rect::new(x, y - 0.7 * size, x + 3.0 * size, y),
                clip: None,
                group: None,
            });
        }
    }
    Page { words: words(&drawing), drawing, problems: Vec::new() }
}

type Lines = Vec<String>;

/// Page `number` of a document in which much repeats, as in real ones.
fn text(number: usize) -> Lines {
    let mut lines = vec![format!("Topic number{}", number / 3)];
    let mut dice = Dice(number as u64 * 7919);
    for _ in 0..6 {
        lines.push((0..6).map(|_| format!("w{}", dice.below(997))).collect::<Vec<_>>().join(" "));
    }
    lines.push("Garden notes".into());
    lines
}

fn read(document: &[Lines], with_digests: bool) -> (Overview, Pages) {
    let info = PageInfo {
        size: [400.0, 300.0],
        media_box: Rect::new(0.0, 0.0, 400.0, 300.0),
        crop_box: Rect::new(0.0, 0.0, 400.0, 300.0),
        rotation: Rotation::None,
        label: None,
        links: Vec::new(),
    };
    let digest = |lines: &Lines| {
        let mut hasher = Hasher::default();
        lines.iter().for_each(|line| hasher.bytes(line.as_bytes()));
        hasher.finish()
    };
    let digests: Vec<Option<Digest>> =
        document.iter().map(|lines| with_digests.then(|| digest(lines))).collect();
    let document_of = Document { pages: vec![info; document.len()], ..Document::default() };
    let pages = document.iter().map(|lines| page(lines)).enumerate().collect();
    (Overview { document: document_of, digests }, pages)
}

fn compare(before: &[Lines], after: &[Lines], with_digests: bool, settings: &Settings) -> Comparison {
    let ((old, old_pages), (new, new_pages)) = (read(before, with_digests), read(after, with_digests));
    let plan = Plan::new(&old, &new, settings);
    // Only what the plan asked for, as the program does it.
    let only = |mut pages: Pages, wanted: &[usize]| {
        pages.retain(|number, _| wanted.contains(number));
        pages
    };
    let (old_pages, new_pages) =
        (only(old_pages, &plan.to_read().before), only(new_pages, &plan.to_read().after));
    plan.compare(&old_pages, &new_pages)
}

/// Every pair as before and after, from 1.
fn pairs(comparison: &Comparison) -> Vec<(usize, usize)> {
    let runs = comparison.unchanged.iter();
    let runs = runs.flat_map(|run| (0..run.count).map(|i| (run.before + i, run.after + i)));
    let mut pairs: Vec<_> =
        runs.chain(comparison.pages.iter().filter_map(|pair| pair.before.zip(pair.after))).collect();
    pairs.sort_unstable();
    pairs
}

fn alone(comparison: &Comparison, status: Status) -> Vec<usize> {
    let pages = comparison.pages.iter().filter(|pair| pair.status == status);
    pages.filter_map(|pair| pair.before.or(pair.after)).collect()
}

#[test]
fn a_thousand_pages_take_less_than_a_second() {
    let before: Vec<Lines> = (0..1000).map(text).collect();
    let removed: BTreeSet<usize> = [3, 90, 91, 92, 200, 333, 500, 501, 777, 940, 999].into();
    let mut after = Vec::new();
    let mut added = Vec::new();
    for (i, lines) in before.iter().enumerate() {
        if i % 110 == 40 {
            after.push(text(5000 + i));
            added.push(after.len());
        }
        if !removed.contains(&i) {
            after.push(lines.clone());
        }
    }
    assert_eq!((added.len(), after.len()), (9, 998));
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &Settings::default());
        assert_eq!(alone(&comparison, Status::Added), added);
        assert_eq!(alone(&comparison, Status::Removed), removed.iter().map(|i| i + 1).collect::<Vec<_>>());
        assert_eq!(comparison.pages.len(), 20, "no other page is named");
    }
    // Without digests every page counts. Other programs may keep the machine busy, so the fastest
    // of a few runs is held against the limit.
    let ((old, old_pages), (new, new_pages)) = (read(&before, false), read(&after, false));
    let time = || {
        let start = Instant::now();
        Plan::new(&old, &new, &Settings::default()).compare(&old_pages, &new_pages);
        start.elapsed().as_secs_f64()
    };
    let fastest = (0..5).map(|_| time()).fold(f64::INFINITY, f64::min);
    println!("the fastest run took {fastest:.3} s");
    assert!(fastest < 1.0, "{fastest} s");
}

/// All pages alike is the worst there is: each page could meet each other one.
#[test]
fn a_thousand_equal_pages_meet_in_order() {
    let before = vec![text(1); 1000];
    for with_digests in [true, false] {
        let comparison = compare(&before, &before[..990], with_digests, &Settings::default());
        assert_eq!(alone(&comparison, Status::Removed).len(), 10);
        assert_eq!(comparison.pages.len(), 10);
    }
}

#[test]
fn a_named_pair_holds_whatever_the_pages_say() {
    let before: Vec<Lines> = (0..6).map(|i| text(i * 10)).collect();
    let after = before.clone();
    let settings = Settings { pairs: vec![[1, 4], [1, 5]], ..Settings::default() };
    for with_digests in [true, false] {
        let comparison = compare(&before, &after, with_digests, &settings);
        assert_eq!(pairs(&comparison), [(1, 1), (2, 5), (2, 6), (3, 3), (4, 4)]);
        assert_eq!(alone(&comparison, Status::Removed), [5, 6]);
        assert_eq!(alone(&comparison, Status::Added), [2]);
    }
}

#[test]
fn two_pages_that_became_one_both_meet_it() {
    let whole = text(3);
    let part = |lines: &[usize]| lines.iter().map(|line| whole[*line].clone()).collect::<Lines>();
    let before = vec![text(40), part(&[0, 1, 2, 3]), part(&[4, 5, 6]), text(50)];
    let after = vec![text(40), whole.clone(), text(50)];
    let comparison = compare(&before, &after, false, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (2, 2), (3, 2), (4, 3)]);
    assert!(comparison.pages.iter().all(|pair| !pair.moved));
}

/// The steps of a slide: the same words on each, another line in red.
fn steps() -> Vec<Lines> {
    let step = |red: usize| {
        let mut lines = text(3);
        lines[red] = format!("!{}", lines[red]);
        lines
    };
    [text(40)].into_iter().chain((1..5).map(step)).chain([text(50)]).collect()
}

/// Without digests the colours alone tell the steps apart, as after a change on every page.
#[test]
fn steps_in_other_colours_meet_themselves() {
    let before = steps();
    let mut removed = before.clone();
    removed.remove(3);
    let mut swapped = before.clone();
    swapped.swap(2, 3);
    for with_digests in [true, false] {
        let comparison = compare(&before, &removed, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(1, 1), (2, 2), (3, 3), (5, 4), (6, 5)]);
        assert_eq!(alone(&comparison, Status::Removed), [4]);
        let comparison = compare(&before, &swapped, with_digests, &Settings::default());
        assert_eq!(pairs(&comparison), [(1, 1), (2, 2), (3, 4), (4, 3), (5, 5), (6, 6)]);
        assert_eq!(comparison.pages.iter().filter(|pair| pair.moved).count(), 1);
    }
}

/// One word in red is so little that only the digests can tell.
#[test]
fn an_equal_page_wins_against_pages_that_are_nearly_equal() {
    let step = |red: usize| {
        let mut lines = text(3);
        for (i, word) in ["first", "second", "third"].into_iter().enumerate() {
            lines.push(if i == red { format!("!{word}") } else { word.to_owned() });
        }
        lines
    };
    let before: Vec<Lines> = [text(40), step(0), step(2), step(3), text(50)].into();
    // The first step went behind the others.
    let after: Vec<Lines> = [text(40), step(2), step(3), step(0), text(50)].into();
    let comparison = compare(&before, &after, true, &Settings::default());
    assert_eq!(pairs(&comparison), [(1, 1), (2, 4), (3, 2), (4, 3), (5, 5)]);
    assert_eq!(comparison.pages.iter().filter(|pair| pair.moved).count(), 1);
}

/// The pages differ in one word and in the number at their lower edge.
#[test]
fn printed_page_numbers_have_no_say() {
    // Row 17 stands 285 pt down on a page of 300 pt.
    let numbered = |pages: &[usize], day: &str| -> Vec<Lines> {
        let page = |(at, topic): (usize, &usize)| {
            let mut lines = vec![String::new(); 18];
            lines[0] = "Same title".into();
            lines[5] = format!("all pages say this but topic{topic}");
            lines[17] = format!("{day} page {}", at + 1);
            lines
        };
        pages.iter().enumerate().map(page).collect()
    };
    let before = numbered(&[1, 2, 3, 4, 5, 6, 7], "Monday");
    let removed = compare(&before, &numbered(&[1, 2, 3, 5, 6, 7], "Friday"), true, &Settings::default());
    assert_eq!(pairs(&removed), [(1, 1), (2, 2), (3, 3), (5, 4), (6, 5), (7, 6)]);
    assert_eq!(alone(&removed, Status::Removed), [4]);
    let swapped = compare(&before, &numbered(&[1, 2, 4, 3, 5, 6, 7], "Friday"), true, &Settings::default());
    assert_eq!(pairs(&swapped), [(1, 1), (2, 2), (3, 4), (4, 3), (5, 5), (6, 6), (7, 7)]);
    assert_eq!(swapped.pages.iter().filter(|pair| pair.moved).count(), 1);
}

/// Numbers that look random and are the same on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % below
    }
}

#[test]
fn random_edits_are_found_again() {
    for seed in 0..40 {
        let mut dice = Dice(seed);
        let before: Vec<Lines> = (0..60).map(text).collect();
        let mut after: Vec<(Lines, Option<usize>)> = Vec::new();
        for (i, lines) in before.iter().enumerate() {
            let mut lines = lines.clone();
            match dice.below(20) {
                0 => continue,
                1 => after.push((text(2000 + i), None)),
                2..5 => {
                    let line = 1 + dice.below(6);
                    lines[line] = format!("other{} words{} here{}", dice.below(999), dice.below(999), i);
                }
                _ => {}
            }
            after.push((lines, Some(i + 1)));
        }
        let from = dice.below(after.len());
        let page = after.remove(from);
        let to = dice.below(after.len());
        after.insert(to, page);
        let mut wanted: Vec<(usize, usize)> =
            after.iter().enumerate().filter_map(|(j, (_, i))| Some(((*i)?, j + 1))).collect();
        wanted.sort_unstable();
        // An added page, or one that only passed an added one, did not move.
        let is_moved = !wanted.is_sorted_by_key(|(_, after)| *after);
        let lines: Vec<Lines> = after.into_iter().map(|(lines, _)| lines).collect();
        for with_digests in [true, false] {
            let comparison = compare(&before, &lines, with_digests, &Settings::default());
            assert_eq!(pairs(&comparison), wanted, "seed {seed}");
            let moved = comparison.pages.iter().filter(|pair| pair.moved).count();
            assert_eq!(moved, usize::from(is_moved), "seed {seed}");
        }
    }
}
