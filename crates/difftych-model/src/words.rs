//! Words from glyphs, by their places on the page.
//!
//! A PDF does not say where a word ends. TeX writes no spaces, other programs do, and the order of
//! drawing need not be the order of reading. So a glyph belongs to a word when it stands where the
//! word goes on: on the same baseline, or raised or lowered as an exponent is, without a gap.

use std::collections::HashMap;

use crate::{Content, Drawing, Glyph, Mode, Point, Rect, Text};

/// What stands between two spaces.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    /// Ligatures are written out. A glyph without a known text is U+FFFD.
    pub text: String,
    /// The glyphs, as indices into the elements of the drawing, in the order of reading. A glyph
    /// painted twice at one place, filled and stroked for instance, follows its twin.
    pub elements: Vec<u32>,
    /// Start and end on the baseline of the largest glyph.
    pub origin: Point,
    pub end: Point,
    /// Of the largest glyph.
    pub size: f32,
    /// The box around the ink of all glyphs.
    pub ink: Rect,
    /// Nothing of it can be seen: invisible text, clipped away or off the page.
    pub hidden: bool,
}

/// All lengths are in em. A wider gap is a space: TeX shrinks one to 0.22, and a thin space
/// (0.17) stays inside a word, as in "z.\,B.".
const GAP: f32 = 0.18;
/// How far a glyph may start before the one it follows, as a letter does below its accent.
const BACK: f32 = 0.3;
/// How far a glyph may be raised or lowered; an exponent is by 0.41.
const RAISE: f32 = 0.5;
/// How far apart two glyphs are when one is painted over the other, also at most half a pt.
const TWIN: f32 = 0.05;
/// Side of the cells in which places are looked up, in pt.
const CELL: f32 = 4.0;

/// The words of a drawing, in the order in which they are painted.
pub fn words(drawing: &Drawing) -> Vec<Word> {
    let mut runs = Runs { drawing, runs: Vec::new(), places: HashMap::new() };
    let mut open = false;
    for (i, element) in drawing.elements.iter().enumerate() {
        let Content::Glyph(glyph) = &element.content else { continue };
        if glyph.text.is_space() {
            if let Some(run) = runs.runs.last_mut().filter(|_| open) {
                run.closed = true;
            }
            open = false;
            continue;
        }
        let hidden = drawing.visible(element).is_none()
            && (element.ink.width() > 0.0 || glyph.mode == Mode::Invisible);
        runs.add(i as u32, glyph, hidden, open);
        open = true;
    }
    let order = join(&runs.runs);
    order.iter().map(|parts| runs.word(parts)).collect()
}

fn glyph(drawing: &Drawing, index: u32) -> Option<&Glyph> {
    match &drawing.elements[index as usize].content {
        Content::Glyph(glyph) => Some(glyph),
        _ => None,
    }
}

/// Glyphs that follow each other on the page and in the order of drawing.
struct Run<'a> {
    elements: Vec<u32>,
    /// Without the twins.
    first: &'a Glyph,
    last: &'a Glyph,
    text: String,
    hidden: bool,
    /// A space glyph follows.
    closed: bool,
}

/// A glyph, its index and its run.
type Placed<'a> = (&'a Glyph, u32, usize);

struct Runs<'a> {
    drawing: &'a Drawing,
    runs: Vec<Run<'a>>,
    /// The glyphs placed so far, by their cell.
    places: HashMap<(i32, i32), Vec<Placed<'a>>>,
}

impl<'a> Runs<'a> {
    /// `open` tells that no space came after the last glyph.
    fn add(&mut self, index: u32, next: &'a Glyph, hidden: bool, open: bool) {
        if let Some((twin, run)) = self.twin(next, hidden) {
            let elements = &mut self.runs[run].elements;
            let place = elements.iter().rposition(|i| *i == twin).map_or(elements.len(), |place| place + 1);
            elements.insert(place, index);
            return;
        }
        let fits = |run: &&mut Run| open && run.hidden == hidden && follows(run.last, next, false);
        if let Some(run) = self.runs.last_mut().filter(fits) {
            run.elements.push(index);
            run.last = next;
            push_text(&mut run.text, &next.text);
        } else {
            let mut text = String::new();
            push_text(&mut text, &next.text);
            let run = Run { elements: vec![index], first: next, last: next, text, hidden, closed: false };
            self.runs.push(run);
        }
        self.places.entry(cell(next.origin)).or_default().push((next, index, self.runs.len() - 1));
    }

    /// A glyph with the same text already painted at this place.
    fn twin(&self, next: &Glyph, hidden: bool) -> Option<(u32, usize)> {
        let reach = (TWIN * next.size).min(0.5);
        let near = around(next.origin, reach).filter_map(|cell| self.places.get(&cell)).flatten();
        let mut twins = near.filter(|(other, _, run)| {
            let (x, y) = (other.origin.x - next.origin.x, other.origin.y - next.origin.y);
            self.runs[*run].hidden == hidden && other.text == next.text && x.hypot(y) < reach
        });
        twins.next().map(|(_, index, run)| (*index, *run))
    }

    fn word(&self, parts: &[usize]) -> Word {
        let parts: Vec<&Run> = parts.iter().map(|i| &self.runs[*i]).collect();
        let elements: Vec<u32> = parts.iter().flat_map(|run| &run.elements).copied().collect();
        let glyphs = || elements.iter().filter_map(|i| glyph(self.drawing, *i));
        let first = parts[0].first;
        let last = parts[parts.len() - 1].last;
        let base = glyphs().fold(first, |base, next| if next.size > base.size { next } else { base });
        let (x, y) = direction(base);
        let on_baseline = |point: Point| {
            let along = (point.x - base.origin.x) * x + (point.y - base.origin.y) * y;
            Point::new(base.origin.x + along * x, base.origin.y + along * y)
        };
        let inked = elements.iter().map(|i| &self.drawing.elements[*i as usize]).filter(
            |element| matches!(&element.content, Content::Glyph(glyph) if glyph.outline.ink.is_some()),
        );
        let (origin, end) = (on_baseline(first.origin), on_baseline(last.end));
        Word {
            text: parts.iter().map(|run| run.text.as_str()).collect(),
            ink: inked
                .map(|element| element.ink)
                .reduce(|all, ink| all.union(&ink))
                .or_else(|| Rect::around([origin, end]))
                .unwrap_or_default(),
            origin,
            end,
            size: base.size,
            hidden: parts[0].hidden,
            elements,
        }
    }
}

/// Joins runs that go on in another one, since the parts of a word may be painted in any order.
/// Gives for each word its runs; the words stay in the order of their earliest run.
fn join(runs: &[Run]) -> Vec<Vec<usize>> {
    let mut starts: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, run) in runs.iter().enumerate() {
        starts.entry(cell(run.first.origin)).or_default().push(i);
    }
    let mut pairs = Vec::new();
    for (i, run) in runs.iter().enumerate().filter(|(_, run)| !run.closed) {
        let last = run.last;
        for j in around(last.end, GAP * last.size).filter_map(|cell| starts.get(&cell)).flatten() {
            let next = runs[*j].first;
            if *j != i && runs[*j].hidden == run.hidden && follows(last, next, true) {
                let (x, y) = (next.origin.x - last.end.x, next.origin.y - last.end.y);
                pairs.push((x.hypot(y), i, *j));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let (mut after, mut before) = (vec![None; runs.len()], vec![None; runs.len()]);
    for (_, i, j) in pairs {
        // Without the last test glyphs of no width could form a ring.
        let ring = std::iter::successors(Some(j), |k| after[*k]).any(|k| k == i);
        if after[i].is_none() && before[j].is_none() && !ring {
            (after[i], before[j]) = (Some(j), Some(i));
        }
    }
    let mut words: Vec<Vec<usize>> = (0..runs.len())
        .filter(|i| before[*i].is_none())
        .map(|i| std::iter::successors(Some(i), |k| after[*k]).collect())
        .collect();
    words.sort_by_key(|parts: &Vec<usize>| parts.iter().min().copied());
    words
}

/// Whether `next` stands where a word goes on after `last`. Strictly: on the same baseline, in the
/// same size and not before the end of `last`.
fn follows(last: &Glyph, next: &Glyph, strictly: bool) -> bool {
    let (size, larger) = (next.size, next.size.max(last.size));
    let ((x, y), (next_x, next_y)) = (direction(last), direction(next));
    let along = |from: Point| (next.origin.x - from.x) * x + (next.origin.y - from.y) * y;
    let across = ((next.origin.y - last.end.y) * x - (next.origin.x - last.end.x) * y).abs();
    let same_way = x * next_x + y * next_y > 0.999;
    if strictly {
        let like = last.size < 1.25 * size && size < 1.25 * last.size;
        return same_way
            && like
            && across < 0.1 * size
            && (-TWIN * size..GAP * size).contains(&along(last.end));
    }
    same_way && across < RAISE * larger && along(last.end) < GAP * size && along(last.origin) > -BACK * size
}

/// Where the text runs, as a vector of length 1.
fn direction(glyph: &Glyph) -> (f32, f32) {
    let (x, y) = (glyph.end.x - glyph.origin.x, glyph.end.y - glyph.origin.y);
    let (x, y) = if x.hypot(y) > 0.01 * glyph.size { (x, y) } else { (glyph.matrix[0], glyph.matrix[1]) };
    let length = x.hypot(y);
    if length > 0.0 { (x / length, y / length) } else { (1.0, 0.0) }
}

fn cell(point: Point) -> (i32, i32) {
    ((point.x / CELL).floor() as i32, (point.y / CELL).floor() as i32)
}

/// The cells within `reach` of a point; not more than a large heading needs.
fn around(point: Point, reach: f32) -> impl Iterator<Item = (i32, i32)> {
    let reach = reach.min(100.0);
    let (left, top) = cell(Point::new(point.x - reach, point.y - reach));
    let (right, bottom) = cell(Point::new(point.x + reach, point.y + reach));
    (left..=right).flat_map(move |x| (top..=bottom).map(move |y| (x, y)))
}

fn push_text(text: &mut String, of: &Text) {
    match of {
        Text::Unknown => text.push(char::REPLACEMENT_CHARACTER),
        Text::Char(char) => push_char(text, *char),
        Text::String(string) => string.chars().for_each(|char| push_char(text, char)),
    }
}

fn push_char(text: &mut String, char: char) {
    match char {
        '\u{fb00}' => text.push_str("ff"),
        '\u{fb01}' => text.push_str("fi"),
        '\u{fb02}' => text.push_str("fl"),
        '\u{fb03}' => text.push_str("ffi"),
        '\u{fb04}' => text.push_str("ffl"),
        _ => text.push(char),
    }
}
