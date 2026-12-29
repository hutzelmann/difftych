//! Words from glyphs, by their places on the page.
//!
//! A PDF does not say where a word ends. TeX writes no spaces, other programs do, and the order of
//! drawing need not be the order of reading. So a glyph belongs to a word when it stands where the
//! word goes on: on the same baseline, or raised or lowered as an exponent is, without a gap. Where
//! the letters themselves are spaced, [`crate::spacing`] finds the words, and [`crate::tight`] where a
//! justified line has very narrow spaces.

use std::collections::{HashMap, HashSet};

use crate::spacing::{self, Gap};
use crate::tight;
use crate::{Content, Drawing, Element, Glyph, Mode, Point, Rect, Text};

/// What stands between two spaces. Dots that lead to a number, as in a table of contents, are a word of
/// their own.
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
    /// The box around the ink of all glyphs, also of those that cannot be seen.
    pub ink: Rect,
    /// Nothing of it can be seen: invisible text, clipped away or off the page. A word that crosses
    /// the edge of the page is not hidden.
    pub hidden: bool,
}

/// All lengths are in em. A wider gap is a space: TeX shrinks one to 0.22 in its own fonts, and a thin
/// space (0.17) stays inside a word, as in "z.\,B.". In other fonts a space may shrink further.
pub(crate) const GAP: f32 = 0.18;
/// How far a glyph may start before the one it follows, as a letter does below its accent.
const BACK: f32 = 0.3;
/// How far a glyph may be raised or lowered; an exponent is by 0.41.
const RAISE: f32 = 0.5;
/// How far apart two glyphs are when one is painted over the other, also at most half a pt.
const TWIN: f32 = 0.05;
/// So many dots in a row fill a line. Four may be an ellipsis and a full stop.
pub const LEADER: usize = 5;
/// Side of the cells in which places are looked up, in pt.
const CELL: f32 = 4.0;

/// Whether a sign fills lines as in a table of contents.
pub fn is_dot(sign: char) -> bool {
    matches!(sign, '.' | '·' | '…')
}

/// The words of a drawing, in the order in which they are painted.
pub fn words(drawing: &Drawing) -> Vec<Word> {
    let mut runs = Runs::of(drawing, &HashSet::new());
    let mut words = chains(&runs.runs, GAP);
    let before_spaces = tight::before_spaces(&runs.runs, &words);
    if !before_spaces.is_empty() {
        runs = Runs::of(drawing, &before_spaces);
        words = chains(&runs.runs, GAP);
    }
    let words = spacing::join(&runs.runs, words);
    words
        .iter()
        .flat_map(|parts| runs.pieces(parts))
        .filter_map(|(piece, hidden)| runs.word(&piece, hidden))
        .collect()
}

/// Whether a glyph can be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sight {
    Seen,
    /// Off the page.
    Off,
    /// Invisible text or clipped away.
    Hidden,
}

impl Sight {
    fn of(drawing: &Drawing, element: &Element, glyph: &Glyph) -> Self {
        if glyph.mode == Mode::Invisible {
            Self::Hidden
        } else if drawing.visible(element).is_some() || element.ink.width() <= 0.0 {
            Self::Seen
        } else if element.ink.intersection(&drawing.frame).is_none() {
            Self::Off
        } else {
            Self::Hidden
        }
    }

    /// The edge of the page does not divide a word. A clip does, since it may show each half of a
    /// word in a colour of its own.
    fn goes_with(self, next: Self) -> bool {
        self == next || self == Self::Off || next == Self::Off
    }
}

fn glyph(drawing: &Drawing, index: u32) -> Option<&Glyph> {
    match &drawing.elements[index as usize].content {
        Content::Glyph(glyph) => Some(glyph),
        _ => None,
    }
}

/// Glyphs that follow each other on the page and in the order of drawing, without the twins.
pub(crate) struct Run<'a> {
    elements: Vec<u32>,
    pub first: &'a Glyph,
    pub last: &'a Glyph,
    /// Between its glyphs.
    pub gaps: Vec<Gap>,
    glyphs: Vec<&'a Glyph>,
    /// Of the first and of the last glyph.
    sight: [Sight; 2],
    /// No glyph of it can be seen.
    hidden: bool,
    /// A space glyph follows.
    pub closed: bool,
    /// A space follows, with or without a glyph.
    ended: bool,
}

impl<'a> Run<'a> {
    /// With their places in the drawing.
    pub fn glyphs(&self) -> impl Iterator<Item = (u32, &'a Glyph)> {
        self.elements.iter().copied().zip(self.glyphs.iter().copied())
    }
}

struct Placed<'a> {
    glyph: &'a Glyph,
    index: u32,
    sight: Sight,
}

struct Runs<'a> {
    drawing: &'a Drawing,
    runs: Vec<Run<'a>>,
    /// The glyphs placed so far, by their cell.
    places: HashMap<(i32, i32), Vec<Placed<'a>>>,
    /// The glyphs painted over another one, by that one.
    twins: HashMap<u32, Vec<u32>>,
}

impl<'a> Runs<'a> {
    /// `before_spaces` are glyphs with a space after them that the PDF does not write.
    fn of(drawing: &'a Drawing, before_spaces: &HashSet<u32>) -> Self {
        let mut runs = Runs { drawing, runs: Vec::new(), places: HashMap::new(), twins: HashMap::new() };
        let mut open = false;
        for (i, element) in drawing.elements.iter().enumerate() {
            let Content::Glyph(glyph) = &element.content else { continue };
            if glyph.text.is_space() {
                if let Some(run) = runs.runs.last_mut().filter(|_| open) {
                    (run.closed, run.ended) = (true, true);
                }
                open = false;
                continue;
            }
            runs.add(i as u32, glyph, Sight::of(drawing, element, glyph), open);
            open = true;
            if before_spaces.contains(&(i as u32)) {
                runs.runs.last_mut().into_iter().for_each(|run| run.ended = true);
            }
        }
        runs
    }

    /// `open` tells that no space came after the last glyph.
    fn add(&mut self, index: u32, next: &'a Glyph, sight: Sight, open: bool) {
        if let Some(twin) = self.twin(next, sight) {
            self.twins.entry(twin).or_default().push(index);
            return;
        }
        let fits =
            |run: &&mut Run| open && !run.ended && run.sight[1].goes_with(sight) && follows(run.last, next);
        if let Some(run) = self.runs.last_mut().filter(fits) {
            run.elements.push(index);
            run.gaps.push(Gap::between(run.last, next));
            run.last = next;
            run.sight[1] = sight;
            run.hidden &= sight != Sight::Seen;
            run.glyphs.push(next);
        } else {
            self.runs.push(Run {
                elements: vec![index],
                first: next,
                last: next,
                gaps: Vec::new(),
                glyphs: vec![next],
                sight: [sight; 2],
                hidden: sight != Sight::Seen,
                closed: false,
                ended: false,
            });
        }
        let placed = Placed { glyph: next, index, sight };
        self.places.entry(cell(next.origin)).or_default().push(placed);
    }

    /// A glyph with the same text already painted at this place.
    fn twin(&self, next: &Glyph, sight: Sight) -> Option<u32> {
        let reach = (TWIN * next.size).min(0.5);
        let near = around(next.origin, reach).filter_map(|cell| self.places.get(&cell)).flatten();
        let mut twins = near.filter(|placed| {
            let other = placed.glyph;
            let (x, y) = (other.origin.x - next.origin.x, other.origin.y - next.origin.y);
            placed.sight == sight && other.text == next.text && x.hypot(y) < reach
        });
        twins.next().map(|placed| placed.index)
    }

    /// The glyphs of a word and whether it is hidden, or those of its pieces if dots fill a part of it.
    fn pieces(&self, parts: &[usize]) -> Vec<(Vec<u32>, bool)> {
        let glyphs: Vec<(u32, bool)> = parts
            .iter()
            .map(|part| &self.runs[*part])
            .flat_map(|run| run.elements.iter().map(|element| (*element, run.hidden)))
            .collect();
        let is_dot = |(index, _): &(u32, bool)| matches!(glyph(self.drawing, *index), Some(Glyph { text: Text::Char(sign), .. }) if is_dot(*sign));
        let mut pieces: Vec<Vec<(u32, bool)>> = Vec::new();
        let mut was_leader = true;
        for piece in glyphs.chunk_by(|a, b| is_dot(a) == is_dot(b)) {
            let is_leader = is_dot(&piece[0]) && piece.len() >= LEADER;
            match pieces.last_mut().filter(|_| !is_leader && !was_leader) {
                Some(last) => last.extend(piece),
                None => pieces.push(piece.to_vec()),
            }
            was_leader = is_leader;
        }
        let hidden = |piece: &[(u32, bool)]| piece.iter().all(|(_, hidden)| *hidden);
        pieces
            .into_iter()
            .map(|piece| (piece.iter().map(|(element, _)| *element).collect(), hidden(&piece)))
            .collect()
    }

    fn word(&self, parts: &[u32], hidden: bool) -> Option<Word> {
        // The last twin comes first.
        let twins = |i: &u32| self.twins.get(i).into_iter().flatten().rev().copied();
        let with_twins = |i: &u32| std::iter::once(*i).chain(twins(i));
        let elements: Vec<u32> = parts.iter().flat_map(with_twins).collect();
        let glyphs = || elements.iter().filter_map(|i| glyph(self.drawing, *i));
        let mut own = parts.iter().filter_map(|i| glyph(self.drawing, *i));
        let mut text = String::new();
        own.clone().for_each(|glyph| push_text(&mut text, &glyph.text));
        let first = own.next()?;
        let last = own.next_back().unwrap_or(first);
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
        Some(Word {
            text,
            ink: inked
                .map(|element| element.ink)
                .reduce(|all, ink| all.union(&ink))
                .or_else(|| Rect::around([origin, end]))
                .unwrap_or_default(),
            origin,
            end,
            size: base.size,
            hidden,
            elements,
        })
    }
}

/// Puts runs one after another that go on in the next one with a gap below `widest`, since the
/// parts of a word may be painted in any order. The chains stay in the order of their earliest run.
pub(crate) fn chains(runs: &[Run], widest: f32) -> Vec<Vec<usize>> {
    let mut starts: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, run) in runs.iter().enumerate() {
        starts.entry(cell(run.first.origin)).or_default().push(i);
    }
    let mut pairs = Vec::new();
    for (i, run) in runs.iter().enumerate().filter(|(_, run)| !run.ended) {
        let last = run.last;
        for j in around(last.end, widest * last.size).filter_map(|cell| starts.get(&cell)).flatten() {
            let next = runs[*j].first;
            let gap = gap_in_line(last, next).filter(|gap| (-TWIN..widest).contains(gap));
            let Some(gap) = gap.filter(|_| *j != i && run.sight[1].goes_with(runs[*j].sight[0])) else {
                continue;
            };
            let (x, y) = (next.origin.x - last.end.x, next.origin.y - last.end.y);
            pairs.push((gap >= GAP, x.hypot(y), i, *j));
        }
    }
    // What makes a word goes first, so a wider search leaves the words together.
    pairs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then((a.2, a.3).cmp(&(b.2, b.3))));
    let (mut after, mut before) = (vec![None; runs.len()], vec![None; runs.len()]);
    for (_, _, i, j) in pairs {
        // Without the last test glyphs of no width could form a ring.
        let ring = std::iter::successors(Some(j), |k| after[*k]).any(|k| k == i);
        if after[i].is_none() && before[j].is_none() && !ring {
            (after[i], before[j]) = (Some(j), Some(i));
        }
    }
    let mut chains: Vec<Vec<usize>> = (0..runs.len())
        .filter(|i| before[*i].is_none())
        .map(|i| std::iter::successors(Some(i), |k| after[*k]).collect())
        .collect();
    in_order(&mut chains);
    chains
}

/// Sorts chains by their earliest run.
pub(crate) fn in_order(chains: &mut [Vec<usize>]) {
    chains.sort_by_key(|parts| parts.iter().min().copied());
}

/// How far `next` starts from the end of `last` along the line and across it, in pt; nothing when
/// it runs another way.
pub(crate) fn apart(last: &Glyph, next: &Glyph) -> Option<(f32, f32)> {
    let ((x, y), (next_x, next_y)) = (direction(last), direction(next));
    let (right, down) = (next.origin.x - last.end.x, next.origin.y - last.end.y);
    (x * next_x + y * next_y > 0.999).then_some((right * x + down * y, (down * x - right * y).abs()))
}

/// The gap between two glyphs in one line and of one size, in em.
fn gap_in_line(last: &Glyph, next: &Glyph) -> Option<f32> {
    let size = next.size;
    let like = last.size < 1.25 * size && size < 1.25 * last.size;
    let (along, across) = apart(last, next).filter(|_| like)?;
    (across < 0.1 * size).then_some(along / size)
}

/// Whether `next` stands where a word goes on after `last`, which is painted right before it: it may
/// be raised or lowered, of another size and the letter below an accent.
fn follows(last: &Glyph, next: &Glyph) -> bool {
    let (size, larger) = (next.size, next.size.max(last.size));
    let (x, y) = direction(last);
    let from_start = (next.origin.x - last.origin.x) * x + (next.origin.y - last.origin.y) * y;
    apart(last, next).is_some_and(|(along, across)| {
        across < RAISE * larger && along < GAP * size && from_start > -BACK * size
    })
}

/// Where the text runs, as a vector of length 1.
pub(crate) fn direction(glyph: &Glyph) -> (f32, f32) {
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
