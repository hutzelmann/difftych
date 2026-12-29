//! Spaces that are narrower than usual, in a justified line that was set too tight.
//!
//! Such a space can be as narrow as a thin space or the gap between spaced letters. What tells it
//! apart is the rest of its line: whole words stand on both sides, or a word and a number, the same gap
//! comes again and again, and the words of the line have no wider ones between them.

use std::collections::{HashMap, HashSet};

use crate::Glyph;
use crate::spacing::{Gap, WIDEST};
use crate::words::{GAP, Run, apart, chains, direction};

/// All lengths are in em. The narrowest space that is looked for.
const NARROWEST: f32 = 0.12;
/// Spaces of one line differ by less; positions in a PDF may be rounded.
const SAME: f32 = 0.01;
/// Letters that are closer hold together in a word, whatever the kerns.
const CLOSE: f32 = 0.05;
/// The thin space of TeX. It neither shrinks nor stretches.
const THIN: f32 = 1.0 / 6.0;
/// How exactly the width of a gap is known.
const EXACT: f32 = 0.003;

/// A glyph and the gap after it.
struct Sign<'a> {
    element: u32,
    glyph: &'a Glyph,
    /// Nothing after the last one.
    gap: Option<Gap>,
}

impl Sign<'_> {
    /// A thin space after a comma, as TeX sets it in a formula.
    fn is_in_list(&self, width: f32) -> bool {
        matches!(self.glyph.text.first_char(), Some(',' | ';')) && (width - THIN).abs() < EXACT
    }
}

/// The spaces of a tight line: from the narrowest one to the widest.
#[derive(Clone, Copy)]
struct Spaces {
    from: f32,
    to: f32,
}

/// The glyphs with a space after them that is too narrow to be seen as one by itself. `words` are what
/// stands together without a gap as wide as a usual space.
pub(crate) fn before_spaces(runs: &[Run], words: &[Vec<usize>]) -> HashSet<u32> {
    let may_be = |word: &Vec<usize>| {
        let gaps = word.iter().flat_map(|run| &runs[*run].gaps);
        gaps.filter(|gap| (NARROWEST..GAP).contains(&gap.width)).nth(1).is_some()
    };
    if !words.iter().any(may_be) {
        return HashSet::new();
    }
    let lines: Vec<Vec<Sign>> = chains(runs, WIDEST).iter().map(|line| signs(runs, line)).collect();
    let own: Vec<Option<Spaces>> = lines.iter().map(|line| spaces(line)).collect();
    // A part of a line that a link or an exponent sets apart may be too short to tell.
    let found: HashMap<i32, (&Glyph, Spaces)> = lines
        .iter()
        .zip(&own)
        .filter_map(|(line, spaces)| Some((height(line[0].glyph), (line[0].glyph, (*spaces)?))))
        .collect();
    let beside = |line: &[Sign]| {
        let first = line[0].glyph;
        let near = (-1..=1).filter_map(|step| found.get(&(height(first).saturating_add(step))));
        near.filter(|(other, _)| is_in_line(other, first)).map(|(_, spaces)| *spaces).next()
    };
    let mut before = HashSet::new();
    for (line, own) in lines.iter().zip(own) {
        let Some(spaces) = own.or_else(|| beside(line)) else { continue };
        let ends = (0..line.len()).filter(|i| is_space(line, *i, spaces));
        before.extend(ends.map(|i| line[i].element));
    }
    before
}

fn signs<'a>(runs: &[Run<'a>], line: &[usize]) -> Vec<Sign<'a>> {
    let glyphs = line.iter().flat_map(|run| runs[*run].glyphs());
    let mut signs: Vec<Sign> = glyphs.map(|(element, glyph)| Sign { element, glyph, gap: None }).collect();
    for i in 1..signs.len() {
        signs[i - 1].gap = Some(Gap::between(signs[i - 1].glyph, signs[i].glyph));
    }
    signs
}

/// In which pt across the line it stands, counted from the corner of the page.
fn height(glyph: &Glyph) -> i32 {
    let (x, y) = direction(glyph);
    (glyph.origin.y * x - glyph.origin.x * y).floor() as i32
}

fn is_in_line(a: &Glyph, b: &Glyph) -> bool {
    let same_size = (a.size - b.size).abs() < 0.05 * a.size;
    same_size && apart(a, b).is_some_and(|(_, across)| across < 0.1 * a.size)
}

/// What a part of a line is, as far as it tells of the spaces around it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// It has two letters that hold together.
    Word,
    /// Two digits or more that hold together, as in "39", "2.4" and "(1997)".
    Number,
    Other,
}

impl Part {
    /// Only signs in line with `base` count. The letters of an index say nothing: a formula may have
    /// thin spaces between such signs.
    fn of(part: &[Sign], base: &Glyph) -> Self {
        let in_line = |sign: &&Sign| is_in_line(sign.glyph, base);
        let is_close = |sign: &Sign| sign.gap.is_some_and(|gap| gap.width < CLOSE);
        let has = |test: fn(char) -> bool| move |sign: &&Sign| sign.glyph.text.first_char().is_some_and(test);
        let letters = |sign: &Sign| is_close(sign) && sign.gap.is_some_and(|gap| gap.letters);
        if part.iter().filter(in_line).any(letters) {
            Self::Word
        } else if part.iter().filter(in_line).filter(has(|char| char.is_ascii_digit())).count() >= 2
            && !part.iter().any(|sign| has(char::is_alphabetic)(&sign))
            && part[..part.len() - 1].iter().all(is_close)
        {
            Self::Number
        } else {
            Self::Other
        }
    }
}

/// The spaces of a line, if it is a tight one.
fn spaces(line: &[Sign]) -> Option<Spaces> {
    let ends = |sign: &Sign| sign.gap.is_none_or(|gap| gap.width >= NARROWEST);
    let parts: Vec<&[Sign]> = line.split_inclusive(ends).collect();
    let (mut words, mut numbers) = (Vec::new(), Vec::new());
    for pair in parts.windows(2) {
        let Some((last, gap)) = pair[0].last().and_then(|last| Some((last, last.gap?))) else { continue };
        if last.is_in_list(gap.width) {
            continue;
        }
        match (Part::of(pair[0], last.glyph), Part::of(pair[1], last.glyph)) {
            (Part::Word, Part::Word) => words.push(gap.width),
            // Not between two numbers: "50\,000" has a thin space.
            (Part::Word, Part::Number) | (Part::Number, Part::Word) => numbers.push(gap.width),
            _ => {}
        }
    }
    // As in "20\,mm" and "Fig.\,12", if no two words have such a space too.
    let is_thin =
        |width: f32| (width - THIN).abs() < EXACT && !words.iter().any(|other| (other - width).abs() < SAME);
    numbers.retain(|width| !is_thin(*width));
    // Numbers are asked only where the words alone do not tell.
    let spaces = most(words.clone()).or_else(|| most([words, numbers].concat()))?;
    // Between spaced letters the same gap is also inside the words.
    let letters = || line.iter().filter_map(|sign| sign.gap).filter(|gap| gap.letters);
    let spaced = letters().filter(|gap| spaces.holds(gap.width)).count();
    (spaces.from < GAP && letters().filter(|gap| gap.width < CLOSE).count() > spaced).then_some(spaces)
}

/// The width that most of the gaps have.
fn most(mut widths: Vec<f32>) -> Option<Spaces> {
    widths.sort_by(f32::total_cmp);
    let (mut most, mut end) = (0..0, 0);
    for start in 0..widths.len() {
        while widths.get(end).is_some_and(|width| *width < widths[start] + SAME) {
            end += 1;
        }
        if end - start > most.len() {
            most = start..end;
        }
    }
    let same = widths.get(most).filter(|same| same.len() >= 2 && 2 * same.len() > widths.len())?;
    Some(Spaces { from: same[0], to: same[same.len() - 1] })
}

impl Spaces {
    fn holds(self, width: f32) -> bool {
        (self.from - EXACT..self.to + EXACT).contains(&width)
    }
}

/// Whether a space comes after this sign. A gap from [`GAP`] on ends a word in any case.
fn is_space(line: &[Sign], at: usize, spaces: Spaces) -> bool {
    let (Some(gap), Some(next)) = (line[at].gap, line.get(at + 1)) else { return false };
    let (last, next) = (line[at].glyph.text.first_char(), next.glyph.text.first_char());
    // TeX shrinks a space less after a sign that ends a part of a sentence.
    let after_sign = last.is_some_and(|last| matches!(last, '.' | ',' | ';' | ':' | '?' | '!'));
    let is_wide = gap.width >= spaces.from - EXACT && gap.width < GAP;
    is_wide
        && (after_sign || gap.width < spaces.to + SAME)
        && !((gap.width - THIN).abs() < EXACT && (!spaces.holds(gap.width) || is_thin(line, at, last, next)))
}

/// Where a thin space is usual: in and after numbers, in "z.\,B." and between dots.
fn is_thin(line: &[Sign], at: usize, last: Option<char>, next: Option<char>) -> bool {
    let is_digit = |char: Option<char>| char.is_some_and(|char| char.is_ascii_digit());
    let is_letter = |sign: &Sign| sign.glyph.text.first_char().is_some_and(char::is_alphabetic);
    let starts =
        at < 2 || line[at - 2].gap.is_none_or(|gap| gap.width >= NARROWEST) || !is_letter(&line[at - 2]);
    let short = last == Some('.') && at > 0 && is_letter(&line[at - 1]) && starts;
    let ends = line.get(at + 2).is_some_and(|sign| sign.glyph.text.first_char() == Some('.'));
    (is_digit(last) && (is_digit(next) || next == Some('%')))
        || (short && ends)
        || (last == Some('.') && next == Some('.'))
}
