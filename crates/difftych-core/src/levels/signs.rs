//! Formulas in a justified line. TeX sets a sign such as + between two spaces that stretch and shrink
//! with the line, so an untouched formula looks a little wider or narrower than before. In a narrow line
//! these spaces nearly vanish, and what were three words is one.

use std::collections::{HashMap, HashSet};
use std::iter::successors;

use difftych_model::{Content, Glyph, Point, Text};

use super::items::Side;
use super::links::{Link, Links, apart};
use super::rows::direction;
use crate::look::{self, Letters};

/// Spaces that differ by less are the same, in pt.
const SAME: f32 = 0.1;
/// The space around a sign is narrower than one between two words, in TeX two thirds of it. One that an
/// author typed is as wide.
const NARROW: f32 = 0.95;
/// Longer formulas are not put together.
const PARTS: usize = 40;

/// Whether TeX may set spaces around a character that stretch. A hyphen is none, a minus is one.
fn is_sign(sign: char) -> bool {
    matches!(sign, '+' | '=' | '<' | '>' | ':' | '±' | '×' | '÷' | '·' | '•' | '†' | '‡')
        || matches!(sign, '\u{2190}'..='\u{22ff}' | '\u{25a0}'..='\u{25ff}' | '\u{2a00}'..='\u{2aff}')
}

/// A letter of a formula.
#[derive(Clone, Copy)]
struct Letter<'a> {
    item: usize,
    /// An index into the elements of its page.
    element: u32,
    glyph: &'a Glyph,
}

impl Letter<'_> {
    fn is_sign(&self) -> bool {
        matches!(&self.glyph.text, Text::Char(char) if is_sign(*char))
    }
}

/// Words one after another, letter by letter.
struct Formula<'s, 'a> {
    side: &'s Side<'a>,
    letters: Vec<Letter<'a>>,
    /// Where the text runs.
    way: Point,
}

impl<'s, 'a> Formula<'s, 'a> {
    fn new(side: &'s Side<'a>, words: &[usize]) -> Option<Self> {
        let way = direction(side.word(*words.first()?)?);
        let mut letters = Vec::new();
        for item in words {
            let elements = &side.page(*item).drawing.elements;
            for element in &side.word(*item)?.elements {
                if let Content::Glyph(glyph) = &elements[*element as usize].content {
                    letters.push(Letter { item: *item, element: *element, glyph });
                }
            }
        }
        Some(Self { side, letters, way })
    }

    fn along(&self, [x, y]: [f32; 2]) -> f32 {
        x * self.way.x + y * self.way.y
    }

    /// The space in front of a letter, unless it starts a line.
    fn space(&self, n: usize) -> Option<f32> {
        let (last, next) = (self.letters[n - 1], self.letters[n]);
        let is_new_line = last.item != next.item && self.side.items[next.item].place.starts_line;
        (!is_new_line).then(|| self.along(apart(last.glyph.end, next.glyph.origin)))
    }

    /// Whether a letter is painted over the one before it.
    fn is_twin(&self, n: usize) -> bool {
        let (last, next) = (self.letters[n - 1].glyph, self.letters[n].glyph);
        let [x, y] = apart(last.origin, next.origin);
        last.text == next.text && x.hypot(y) < SAME
    }
}

/// Two formulas with the same letters.
struct Pair<'s, 'a> {
    old: Formula<'s, 'a>,
    new: Formula<'s, 'a>,
    /// The letters in front of which a space may differ: a sign, or what follows it.
    cuts: Vec<usize>,
}

impl<'s, 'a> Pair<'s, 'a> {
    fn new(old: Formula<'s, 'a>, new: Formula<'s, 'a>) -> Option<Self> {
        let count = old.letters.len();
        if count == 0 || count != new.letters.len() {
            return None;
        }
        let is_cut = |n: &usize| {
            (old.letters[*n].is_sign() || old.letters[n - 1].is_sign())
                && !old.is_twin(*n)
                && !new.is_twin(*n)
        };
        let cuts: Vec<usize> = (1..count).filter(is_cut).collect();
        // Any other space between two words makes them two.
        let is_whole = |formula: &Formula<'_, '_>| {
            (1..count).all(|n| {
                formula.letters[n - 1].item == formula.letters[n].item || cuts.binary_search(&n).is_ok()
            })
        };
        (!cuts.is_empty() && is_whole(&old) && is_whole(&new)).then_some(Self { old, new, cuts })
    }

    fn way(&self, n: usize) -> [f32; 2] {
        apart(self.old.letters[n].glyph.origin, self.new.letters[n].glyph.origin)
    }

    /// Whether nothing differs but the spaces around signs, and these as a justified line makes them.
    fn is_same(&self, letters: &Letters) -> bool {
        let ends = self.cuts.iter().copied().chain([self.old.letters.len()]);
        let starts = [0].into_iter().chain(self.cuts.iter().copied());
        starts.zip(ends).all(|(from, to)| self.same_part(from, to, letters))
            && self.cuts.iter().all(|cut| self.is_even(*cut))
            && self.are_narrow()
    }

    fn same_part(&self, from: usize, to: usize, letters: &Letters) -> bool {
        let elements = |formula: &Formula<'_, '_>| -> Vec<u32> {
            formula.letters[from..to].iter().map(|letter| letter.element).collect()
        };
        let drawing = |formula: &Formula<'s, 'a>| &formula.side.page(formula.letters[from].item).drawing;
        let [x, y] = self.way(from);
        look::same_word(
            (drawing(&self.old), &elements(&self.old)),
            (drawing(&self.new), &elements(&self.new)),
            Point::new(x, y),
            letters,
        )
    }

    /// By how much the space in front of a letter grew; nothing at the end of a line.
    fn growth(&self, n: usize) -> Option<f32> {
        Some(self.new.space(n)? - self.old.space(n)?)
    }

    /// Whether a letter is still as high above the line, and the space in front of it is the same or grew
    /// as much as that on the other side of its sign.
    fn is_even(&self, cut: usize) -> bool {
        let is_sign = |n: usize| self.old.letters[n].is_sign();
        // TeX breaks a formula behind a sign only.
        let Some(growth) = self.growth(cut) else { return is_sign(cut - 1) };
        let ([x, y], [last_x, last_y]) = (self.way(cut), self.way(cut - 1));
        let across = (x - last_x) * self.old.way.y - (y - last_y) * self.old.way.x;
        let at = self.cuts.binary_search(&cut).unwrap_or_default();
        let as_much = |other: Option<usize>| {
            let other = other.and_then(|at| self.cuts.get(at)).and_then(|other| self.growth(*other));
            other.is_none_or(|other| (other - growth).abs() < SAME)
        };
        across.abs() < SAME
            && (growth.abs() < SAME
                || is_sign(cut) && as_much(Some(at + 1))
                || is_sign(cut - 1) && as_much(at.checked_sub(1)))
    }

    /// Whether the spaces that differ are narrower than those between the words of their lines.
    fn are_narrow(&self) -> bool {
        let differs = |n: &usize| self.growth(*n).is_some_and(|growth| growth.abs() >= SAME);
        [&self.old, &self.new].into_iter().all(|formula| {
            let mut known: HashMap<usize, Option<f32>> = HashMap::new();
            // A slanting letter in front of a sign adds to the space, so the one behind counts.
            let mut behind = self.cuts.iter().filter(|cut| differs(cut)).filter(|cut| {
                formula.letters[**cut - 1].is_sign()
                    || !self.cuts.contains(&(**cut + 1))
                    || !differs(&(**cut + 1))
            });
            behind.all(|cut| {
                let item = formula.letters[*cut].item;
                let words = *known.entry(item).or_insert_with(|| between_words(formula.side, item));
                words.zip(formula.space(*cut)).is_some_and(|(words, space)| space < NARROW * words)
            })
        })
    }
}

/// The narrowest space between two words of the line in which a word stands.
fn between_words(side: &Side<'_>, item: usize) -> Option<f32> {
    let back =
        |item: &usize| side.items[*item].place.previous.filter(|_| !side.items[*item].place.starts_line);
    let first = successors(Some(item), back).last()?;
    let ahead =
        |item: &usize| side.items[*item].place.next.filter(|next| !side.items[*next].place.starts_line);
    let spaces = successors(Some(first), ahead).filter_map(|item| {
        let (last, next) = (side.word(item)?, side.word(ahead(&item)?)?);
        let way = direction(last);
        let [x, y] = apart(last.end, next.origin);
        // A slanting letter leaves room in front of a comma.
        let is_word = next.text.starts_with(char::is_alphanumeric) && !meet_at_sign(&last.text, &next.text);
        is_word.then_some(x * way.x + y * way.y)
    });
    spaces.reduce(f32::min)
}

fn meet_at_sign(last: &str, next: &str) -> bool {
    last.ends_with(is_sign) || next.starts_with(is_sign)
}

/// Whether two words with the same text differ only in the spaces around signs.
pub fn same_word(before: (&Side<'_>, usize), after: (&Side<'_>, usize), letters: &Letters) -> bool {
    pair((before.0, &[before.1]), (after.0, &[after.1])).is_some_and(|pair| pair.is_same(letters))
}

fn pair<'s, 'a>(old: (&'s Side<'a>, &[usize]), new: (&'s Side<'a>, &[usize])) -> Option<Pair<'s, 'a>> {
    Pair::new(Formula::new(old.0, old.1)?, Formula::new(new.0, new.1)?)
}

/// Joins formulas that are one word on one side and several on the other. `old` and `new` are free words
/// that follow each other.
pub fn join(links: &mut Links<'_, '_>, old: &[usize], new: &[usize]) {
    let sides = (links.sides.before, links.sides.after);
    let mut others: HashMap<String, Vec<&[usize]>> = HashMap::new();
    for (text, parts) in formulas(sides.1, new) {
        others.entry(text).or_default().push(parts);
    }
    let mut used: [HashSet<usize>; 2] = Default::default();
    for (text, parts) in formulas(sides.0, old) {
        if parts.iter().any(|part| used[0].contains(part)) {
            continue;
        }
        let found = others.get(&text).into_iter().flatten().find_map(|others| {
            let fits = parts.len() + others.len() > 2 && !others.iter().any(|part| used[1].contains(part));
            let pair = pair((sides.0, parts), (sides.1, others)).filter(|_| fits)?;
            links.look_same(|letters| pair.is_same(letters)).then_some((pair, others))
        });
        if let Some((pair, others)) = found {
            join_letters(links, &pair);
            used[0].extend(parts);
            used[1].extend(*others);
        }
    }
}

/// All words in a row that only signs divide, as one text, those that start first and are longest first.
fn formulas<'r>(side: &Side<'_>, run: &'r [usize]) -> Vec<(String, &'r [usize])> {
    let text = |at: usize| side.word(run[at]).map_or("", |word| word.text.as_str());
    let mut found = Vec::new();
    for from in 0..run.len() {
        let start = found.len();
        let mut whole = String::new();
        for to in from..run.len().min(from + PARTS) {
            if to > from && !meet_at_sign(text(to - 1), text(to)) {
                break;
            }
            whole.push_str(text(to));
            if whole.contains(is_sign) {
                found.push((whole.clone(), &run[from..=to]));
            }
        }
        found[start..].reverse();
    }
    found
}

/// Each word gets the partner and the shift of its first letter.
fn join_letters(links: &mut Links<'_, '_>, pair: &Pair<'_, '_>) {
    for (n, (old, new)) in pair.old.letters.iter().zip(&pair.new.letters).enumerate() {
        let by = pair.way(n);
        links.before[old.item].get_or_insert(Link { item: new.item, by, same: true });
        links.after[new.item].get_or_insert(Link { item: old.item, by, same: true });
    }
}
