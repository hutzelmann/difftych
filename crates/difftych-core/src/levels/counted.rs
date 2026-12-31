//! Numbers that only counted on and stand in a box, on a tint or at a line of their own. They have no mark, so
//! they explain less than a changed word does: just the width that their own digits need.

use std::collections::{BTreeMap, BTreeSet};

use difftych_model::{Content, Rect};

use super::UNSEEN;
use super::items::Side;
use super::links::{Link, Links};
use super::noise::Ruled;
use super::rows;
use crate::result::Sides;

/// The numbers that `noise` made partners of others that mean the same.
pub struct Counted {
    /// The earlier and the later ones.
    words: Sides<BTreeSet<usize>>,
    /// Those that are partners of each other.
    pairs: BTreeSet<(usize, usize)>,
}

/// What stands on one side at a drawing.
#[derive(Default)]
struct Held {
    words: BTreeSet<usize>,
    /// From the start of the first letter to the end of the last one, and from the first line to the last one.
    text: Option<Rect>,
    /// So many letters of its words stand beside it.
    beside: usize,
    /// How much room each of its lines has between its letters.
    room: Vec<f32>,
}

impl Counted {
    pub fn new(links: &Links<'_, '_>, ruled: &[Ruled]) -> Self {
        let mut found = Self { words: Sides::default(), pairs: BTreeSet::new() };
        for (before, after) in ruled.iter().map(|one| one.items) {
            if links.before()[before].is_some_and(|link| link.item == after) {
                found.words.before.insert(before);
                found.pairs.insert((before, after));
            }
            if links.after()[after].is_some_and(|link| link.item == before) {
                found.words.after.insert(after);
            }
        }
        found
    }

    /// The drawings that lie behind a number and those that lie behind its partner. Of several boxes in a line one
    /// may have found another one that is as wide as it was.
    pub fn grounds(&self, links: &Links<'_, '_>) -> Vec<(usize, usize)> {
        let sides = links.sides;
        let at = |side: &Side<'_>, word: usize| -> Vec<usize> {
            let middle = side.items[word].area.middle();
            let middle = Rect::new(middle.x, middle.y, middle.x, middle.y);
            let is_there =
                |i: &usize| !side.items[*i].is_word() && side.items[*i].area.contains(&middle, 0.0);
            side.on(side.items[word].page).filter(is_there).collect()
        };
        let mut found = Vec::new();
        for (before, after) in &self.pairs {
            let others = at(sides.after, *after);
            for ground in at(sides.before, *before) {
                let pairs = others.iter().map(|other| (ground, *other));
                found.extend(pairs.filter(|pair| self.explain_box(links, *pair)));
            }
        }
        found
    }

    /// Whether such a number is among some earlier words or some later ones.
    pub fn is_in(&self, old: &[usize], new: &[usize]) -> bool {
        old.iter().any(|word| self.words.before.contains(word))
            || new.iter().any(|word| self.words.after.contains(word))
    }

    /// Whether a box only got wider or narrower because a number on it counted on: the same words stand on it,
    /// with as much space before, between and behind them.
    pub fn explain_box(&self, links: &Links<'_, '_>, (before, after): (usize, usize)) -> bool {
        let sides = links.sides;
        let words = |side: &Side<'_>, item: usize| -> Vec<usize> {
            let Rect { top, bottom, .. } = side.items[item].area;
            let is_on = |word: &usize| (top..=bottom).contains(&side.items[*word].area.middle().y);
            side.on(side.items[item].page).filter(|i| side.items[*i].is_word() && is_on(i)).collect()
        };
        let has_any = |side: &Side<'_>, item: usize, counted: &BTreeSet<usize>| {
            side.on(side.items[item].page).any(|word| counted.contains(&word))
        };
        (has_any(sides.before, before, &self.words.before) || has_any(sides.after, after, &self.words.after))
            && self.explain(
                links,
                (before, after),
                (&words(sides.before, before), &words(sides.after, after)),
            )
    }

    /// The same for two drawings and the words that may stand at them.
    pub fn explain(
        &self,
        links: &Links<'_, '_>,
        (before, after): (usize, usize),
        (old, new): (&[usize], &[usize]),
    ) -> bool {
        let sides = links.sides;
        let (from, to) = (sides.before.items[before].area, sides.after.items[after].area);
        let (old, new) = (held(sides.before, old, &from), held(sides.after, new, &to));
        let (Some(a), Some(b)) = (old.text, new.text) else { return false };
        let is_met = |link: Option<Link>, there: &BTreeSet<usize>| {
            link.is_some_and(|link| link.same && there.contains(&link.item))
        };
        let has_number = old.words.iter().any(|word| self.words.before.contains(word))
            || new.words.iter().any(|word| self.words.after.contains(word));
        // How much more space there is above the text, and before, between and behind its letters.
        let above = ((b.top - to.top) - (a.top - from.top)).abs();
        let space = ((b.left - to.left) - (a.left - from.left)).abs()
            + ((to.right - b.right) - (from.right - a.right)).abs()
            + old.room.iter().zip(&new.room).map(|(a, b)| (b - a).abs()).sum::<f32>();
        has_number
            && old.beside == new.beside
            && old.room.len() == new.room.len()
            && above <= UNSEEN
            && space <= UNSEEN
            && old.words.iter().all(|word| is_met(links.before()[*word], &new.words))
            && new.words.iter().all(|word| is_met(links.after()[*word], &old.words))
    }
}

/// Of some words those with a letter between the ends of a drawing.
fn held(side: &Side<'_>, words: &[usize], area: &Rect) -> Held {
    let mut held = Held::default();
    let mut lengths: BTreeMap<usize, (Rect, f32)> = BTreeMap::new();
    for word in words {
        let letters = side.elements(*word).into_iter().filter_map(|element| match &element.content {
            Content::Glyph(glyph) => {
                Some(Rect::new(glyph.origin.x, glyph.origin.y, glyph.end.x, glyph.origin.y))
            }
            _ => None,
        });
        let is_at = |letter: &Rect| (area.left..=area.right).contains(&letter.middle().x);
        let (at, beside): (Vec<_>, Vec<_>) = letters.partition(is_at);
        let filled = at.iter().map(Rect::width).sum();
        let Some(reach) = at.into_iter().reduce(|all, letter| all.union(&letter)) else { continue };
        held.words.insert(*word);
        held.beside += beside.len();
        held.text = Some(held.text.map_or(reach, |all| all.union(&reach)));
        lengths.insert(*word, (reach, filled));
    }
    let lines = rows::level_rows(lengths.keys().filter_map(|word| Some((*word, side.word(*word)?))));
    let room = |line: &rows::Words| {
        let filled: f32 = line.iter().map(|word| lengths[word].1).sum();
        let reach = line.iter().map(|word| lengths[word].0).reduce(|all, word| all.union(&word));
        reach.map_or(0.0, |reach| reach.width() - filled)
    };
    held.room = lines.iter().map(room).collect();
    held
}
