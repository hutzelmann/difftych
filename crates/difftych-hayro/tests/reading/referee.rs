//! Places of glyphs and words against MuPDF and Poppler, outside programs that share no code with
//! hayro.
//!
//! Poppler (`pdftotext`) is the referee: it adds up the widths of glyphs exactly, but writes down
//! words only. MuPDF is a second look at every single glyph, with a wider limit. Both tests run where
//! the programs are installed. MuPDF also wrote down the words of all cases (`before.words`), so
//! those are always compared. `REFEREE=a.pdf:b.pdf` adds files, with `;`
//! between them on Windows.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use difftych_hayro::Pdf;
use difftych_model::{Content, Page, Point, Rect, Text, Word};

/// Against Poppler, for start and end of a word.
const MOST_TO_POPPLER: f32 = 0.001;
/// Against MuPDF. It rounds the widths of glyphs to a thousandth of an em, which adds up along a
/// line: 0.17 pt at most were measured on narrow pages, 0.27 pt on wide ones.
const MOST: f32 = 0.17;
const MOST_IF_WIDE: f32 = 0.3;
/// In pt.
const WIDE: f32 = 400.0;
/// Of all glyphs.
const MEDIAN: f32 = 0.012;

fn pdfs_of_cases() -> Vec<PathBuf> {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/cases");
    let mut found = Vec::new();
    for case in std::fs::read_dir(cases).unwrap() {
        let folder = case.unwrap().path();
        if folder.is_dir() {
            let files = std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().path());
            found.extend(files.filter(|file| file.extension().is_some_and(|kind| kind == "pdf")));
        }
    }
    found.sort();
    found
}

/// Those, the pages with vertical text and with spaced letters, and the files of `REFEREE`.
fn pdfs() -> Vec<PathBuf> {
    let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files");
    let files = ["vertical.pdf", "spaced.pdf", "spaced-marp.pdf"].map(|name| files.join(name));
    let more = std::env::var("REFEREE").unwrap_or_default();
    let more: Vec<PathBuf> =
        std::env::split_paths(&more).filter(|path| !path.as_os_str().is_empty()).collect();
    pdfs_of_cases().into_iter().chain(files).chain(more).collect()
}

fn is_missing(program: &str) -> bool {
    let missing = Command::new(program).arg("-v").output().is_err();
    if missing {
        // Not `println`: that is shown only when the test fails.
        let _ = writeln!(std::io::stderr(), "NOT CHECKED against {program}, which is not installed");
    }
    missing
}

fn read(path: &Path) -> Vec<Page> {
    let pdf = Pdf::open(std::fs::read(path).unwrap()).unwrap();
    let pages: Vec<usize> = (0..pdf.page_count()).collect();
    pdf.read(&pages, 4).into_iter().map(|page| page.unwrap()).collect()
}

/// A character and its place on its page.
type Placed = (String, Point);

/// `mutool trace` writes each glyph on a line, after a line with the matrix of its text.
fn glyphs_of_referee(path: &Path) -> Option<Vec<Vec<Placed>>> {
    let output = Command::new("mutool").arg("trace").arg(path).output().ok()?;
    let mut pages = Vec::new();
    let mut matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for line in String::from_utf8_lossy(&output.stdout).lines().map(str::trim) {
        let attribute = |name: &str| {
            let start = line.find(&format!(" {name}=\""))? + name.len() + 3;
            line[start..].split('"').next()
        };
        if line.starts_with("<page ") {
            pages.push(Vec::new());
        } else if line.starts_with("<g ") {
            let number = |name| attribute(name)?.parse::<f32>().ok();
            let (x, y) = (number("x")?, number("y")?);
            let [a, b, c, d, e, f] = matrix;
            let place = Point::new(a * x + c * y + e, b * x + d * y + f);
            pages.last_mut()?.push((unescaped(attribute("unicode").unwrap_or_default()), place));
        } else if let Some(transform) = attribute("transform").filter(|_| line.contains("_text")) {
            let numbers: Vec<f32> = transform.split(' ').filter_map(|number| number.parse().ok()).collect();
            matrix = numbers.try_into().ok()?;
        }
    }
    Some(pages)
}

fn unescaped(text: &str) -> String {
    let code = text.strip_prefix("&#x").and_then(|rest| rest.strip_suffix(';'));
    let char = code.and_then(|code| u32::from_str_radix(code, 16).ok()).and_then(char::from_u32);
    char.map_or_else(
        || {
            let pairs = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")];
            pairs.iter().fold(text.to_owned(), |text, (code, char)| text.replace(code, char))
        },
        String::from,
    )
}

/// How far each of our glyphs is from the nearest one of the referee with the same text, or, since
/// the two may read a symbol otherwise, from any glyph at its very place; and those without one or
/// too far from it.
fn compare(page: &Page, referee: &[Placed]) -> (Vec<f32>, Vec<String>) {
    let cell = |place: Point| ((place.x / 3.0).round() as i32, (place.y / 3.0).round() as i32);
    let mut grid: HashMap<(i32, i32), Vec<&Placed>> = HashMap::new();
    referee.iter().for_each(|glyph| grid.entry(cell(glyph.1)).or_default().push(glyph));
    let most = if page.drawing.frame.width() > WIDE { MOST_IF_WIDE } else { MOST };
    let (mut distances, mut wrong) = (Vec::new(), Vec::new());
    for element in &page.drawing.elements {
        let Content::Glyph(glyph) = &element.content else { continue };
        let text = match &glyph.text {
            Text::Unknown => continue,
            text if text.is_space() => continue,
            Text::Char(char) => char.to_string(),
            Text::String(text) => text.to_string(),
        };
        let (x, y) = cell(glyph.origin);
        let near = (x - 1..=x + 1).flat_map(|x| (y - 1..=y + 1).map(move |y| (x, y)));
        let distance = near
            .filter_map(|cell| grid.get(&cell))
            .flatten()
            .map(|(other, place)| {
                let same = *other == text || text.starts_with(other.as_str());
                (same, (place.x - glyph.origin.x).abs().max((place.y - glyph.origin.y).abs()))
            })
            .filter(|(same, distance)| *same || *distance <= most)
            .map(|(_, distance)| distance)
            .min_by(f32::total_cmp);
        if distance.is_none_or(|distance| distance > most) {
            wrong.push(format!("{text} at {:?} is off by {distance:?}", glyph.origin));
        }
        distances.extend(distance);
    }
    (distances, wrong)
}

#[test]
fn glyphs_stand_where_the_referee_puts_them() {
    if is_missing("mutool") {
        return;
    }
    let (mut all, mut wrong) = (Vec::new(), Vec::new());
    for path in pdfs() {
        let name = path.display();
        let Some(referee) = glyphs_of_referee(&path) else { panic!("{name}: cannot read what mutool says") };
        let (mut distances, mut off) = (Vec::new(), Vec::new());
        for (page, referee) in read(&path).iter().zip(&referee) {
            let (near, far) = compare(page, referee);
            distances.extend(near);
            off.extend(far);
        }
        let (median, most) = summary(&mut distances);
        println!("{name}: {} glyphs, median {median:.4} pt, most {most:.4} pt", distances.len());
        if !off.is_empty() {
            off.truncate(5);
            wrong.push(format!("{name}: {off:?}"));
        }
        all.extend(distances);
    }
    let (median, most) = summary(&mut all);
    println!("all {} glyphs: median {median:.4} pt, most {most:.4} pt", all.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(median <= MEDIAN, "median {median}");
}

/// The one in the middle and the largest.
fn summary(distances: &mut [f32]) -> (f32, f32) {
    distances.sort_by(f32::total_cmp);
    let at = |i: usize| distances.get(i).copied().unwrap_or_default();
    (at(distances.len() / 2), at(distances.len().saturating_sub(1)))
}

/// Start and end of each upright word on each page.
fn words_of_poppler(path: &Path) -> Vec<Vec<(String, f32, f32, f32)>> {
    let output = Command::new("pdftotext").arg("-bbox").arg(path).arg("-").output().unwrap();
    let mut pages = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines().map(str::trim) {
        if line.starts_with("<page ") {
            pages.push(Vec::new());
        } else if let (Some(line), Some(page)) = (line.strip_prefix("<word xMin="), pages.last_mut()) {
            let numbers: Vec<f32> = line.split('"').filter_map(|part| part.parse().ok()).collect();
            let text = line.split_once('>').and_then(|(_, rest)| rest.strip_suffix("</word>")).unwrap();
            page.push((unescaped(text), numbers[0], numbers[2], numbers[3]));
        }
    }
    pages
}

#[test]
fn words_start_and_end_where_poppler_puts_them() {
    if is_missing("pdftotext") {
        return;
    }
    let (mut distances, mut wrong) = (Vec::new(), Vec::new());
    for path in pdfs() {
        for (page, words) in read(&path).iter().zip(words_of_poppler(&path)) {
            for word in page.words.iter().filter(|word| word.origin.y == word.end.y) {
                // Poppler gives the box of the font, which holds the baseline.
                let same = words.iter().filter(|(text, _, _, bottom)| {
                    *text == word.text && (bottom - word.origin.y).abs() < word.size
                });
                let apart = same
                    .map(|(_, start, end, _)| (start - word.origin.x).abs().max((end - word.end.x).abs()));
                // Words that Poppler divides otherwise have no partner; those are not counted.
                let Some(distance) = apart.min_by(f32::total_cmp).filter(|distance| *distance < 1.0) else {
                    continue;
                };
                if distance > MOST_TO_POPPLER {
                    wrong.push(format!("{}: {:?} is off by {distance}", path.display(), word.text));
                }
                distances.push(distance);
            }
        }
    }
    let (median, most) = summary(&mut distances);
    println!("{} words: median {median:.4} pt, most {most:.4} pt", distances.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One line of a word file.
struct Expected {
    page: usize,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    text: String,
}

impl Expected {
    /// An upright word starts at the left of its box and stands on its bottom. In a turned line the
    /// box says only where it starts and ends along the line, and in a slanted one only what is around it.
    fn is_at(&self, word: &Word) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() <= MOST;
        let upright = near(word.origin.x, self.left) && near(word.origin.y, self.bottom);
        let turned = near(word.origin.y, self.top) && (self.left - MOST..self.right).contains(&word.origin.x);
        let is_in = |place: Point| {
            Rect::new(self.left, self.top, self.right, self.bottom)
                .contains(&Rect::new(place.x, place.y, place.x, place.y), MOST)
        };
        let is_slanted = !near(word.origin.x, word.end.x) && !near(word.origin.y, word.end.y);
        (upright && near(word.end.x, self.right))
            || (turned && near(word.end.y, self.bottom))
            || (is_slanted && is_in(word.origin) && is_in(word.end))
    }

    /// A thin space, as between the dots of "[39]. . .", stays inside a word here; MuPDF divides it.
    fn is_within(&self, word: &Word) -> bool {
        (word.origin.y - self.bottom).abs() <= MOST
            && word.origin.x <= self.left + MOST
            && word.end.x >= self.right - MOST
            && word.text.contains(&self.text)
    }
}

/// The word file of a PDF: page, left, top, right, baseline and text, with tabs between.
fn words_of_referee(path: &Path) -> Vec<Expected> {
    let text = std::fs::read_to_string(path).unwrap();
    let words = text.lines().filter(|line| line.contains('\t')).map(|line| {
        let fields: Vec<&str> = line.splitn(6, '\t').collect();
        let number = |i: usize| fields[i].parse::<f32>().unwrap();
        Expected {
            page: fields[0].parse().unwrap(),
            left: number(1),
            top: number(2),
            right: number(3),
            bottom: number(4),
            text: fields[5].to_owned(),
        }
    });
    words.collect()
}

#[test]
fn words_are_those_of_the_referee() {
    let (mut wrong, mut count) = (Vec::new(), 0);
    for path in pdfs_of_cases() {
        let referee = path.with_extension("words");
        if !referee.is_file() {
            continue;
        }
        let pages = read(&path);
        let document = Pdf::open(std::fs::read(&path).unwrap()).unwrap().document().unwrap();
        for mut expected in words_of_referee(&referee) {
            // MuPDF draws the values of a form itself; the page does not have them.
            let place = Rect::new(expected.left, expected.top, expected.right, expected.bottom);
            let fields = &document.pages[expected.page - 1].fields;
            if fields.iter().any(|field| field.area.contains(&place, 0.0)) {
                continue;
            }
            count += 1;
            let words = &pages[expected.page - 1].words;
            // The mark before a list item stands apart; MuPDF puts it to the first word.
            if let Some(text) = expected.text.strip_prefix('▶').filter(|text| !text.is_empty()) {
                let item = words
                    .iter()
                    .find(|word| word.text == text && (word.end.x - expected.right).abs() <= MOST);
                expected.left = item.map_or(expected.left, |word| word.origin.x);
                expected.text = text.to_owned();
            }
            let found = words.iter().find(|word| expected.is_at(word)).map(|word| &word.text);
            let within = || words.iter().any(|word| expected.is_within(word));
            if found != Some(&expected.text) && !within() {
                let Expected { page, left, bottom, text, .. } = &expected;
                let name = path.display();
                wrong.push(format!("{name} page {page}: {text:?} at {left}, {bottom} is {found:?}"));
            }
        }
    }
    println!("{count} words");
    assert!(wrong.is_empty(), "{} of {count}:\n{}", wrong.len(), wrong.join("\n"));
}
