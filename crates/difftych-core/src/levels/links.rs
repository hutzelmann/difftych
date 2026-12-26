//! Who is whose partner.

use std::collections::HashMap;

use difftych_model::Point;

use super::items::{Side, same_look};
use super::signs;
use super::wording::Wording;
use crate::look::{self, Letters};
use crate::result::Sides;

/// The partner of an item in the other document.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    pub item: usize,
    /// How far it went from before to after, right and down.
    pub by: [f32; 2],
    /// Whether both look the same.
    pub same: bool,
}

/// All items of both documents with their partners.
pub struct Links<'s, 'a> {
    pub sides: Sides<&'s Side<'a>>,
    pub before: Vec<Option<Link>>,
    pub after: Vec<Option<Link>>,
    /// Known once whole rows have their partners.
    pub wording: Option<Wording>,
    letters: Letters,
}

/// Where the later items with a number are, from top to bottom.
pub type Index = HashMap<(usize, u32), Vec<usize>>;

pub fn index(side: &Side<'_>) -> Index {
    let mut index = Index::new();
    for (i, item) in side.items.iter().enumerate() {
        index.entry((item.page, item.key)).or_default().push(i);
    }
    let down = |i: &usize| side.items[*i].at.y;
    index.values_mut().for_each(|same| same.sort_by(|a, b| down(a).total_cmp(&down(b)).then(a.cmp(b))));
    index
}

pub fn apart(from: Point, to: Point) -> [f32; 2] {
    [to.x - from.x, to.y - from.y]
}

/// The larger of the ways across and down.
pub fn far(by: [f32; 2]) -> f32 {
    by[0].abs().max(by[1].abs())
}

pub fn alike(a: [f32; 2], b: [f32; 2], near: f32) -> bool {
    (a[0] - b[0]).abs() <= near && (a[1] - b[1]).abs() <= near
}

impl<'s, 'a> Links<'s, 'a> {
    pub fn new(before: &'s Side<'a>, after: &'s Side<'a>) -> Self {
        Self {
            before: vec![None; before.items.len()],
            after: vec![None; after.items.len()],
            sides: Sides { before, after },
            wording: None,
            letters: Letters::default(),
        }
    }

    /// Whether two items may still be joined.
    pub fn is_free(&self, before: usize, after: usize) -> bool {
        self.before[before].is_none() && self.after[after].is_none() && !self.are_apart(before, after)
    }

    /// Whether two words stand in rows that only have the cells in common that all rows have.
    fn are_apart(&self, before: usize, after: usize) -> bool {
        self.wording.as_ref().is_some_and(|wording| wording.are_apart(self, before, after))
    }

    /// How far a later item stands from an earlier one.
    pub fn way(&self, before: usize, after: usize) -> [f32; 2] {
        apart(self.sides.before.items[before].at, self.sides.after.items[after].at)
    }

    pub fn join(&mut self, before: usize, after: usize) {
        let (old, new) = ((self.sides.before, before), (self.sides.after, after));
        let same = same_look(old, new, &self.letters) || signs::same_word(old, new, &self.letters);
        self.join_as(before, after, same);
    }

    /// Asks something that needs the letters compared so far.
    pub fn look_same(&self, ask: impl FnOnce(&Letters) -> bool) -> bool {
        ask(&self.letters)
    }

    /// Joins two items. One of them may have a partner on another page and keep it, which `keeps` tells.
    pub fn join_copy(&mut self, before: usize, after: usize, keeps: Sides<bool>) {
        let same = same_look((self.sides.before, before), (self.sides.after, after), &self.letters);
        let by = self.way(before, after);
        if !keeps.before {
            self.part_before(before);
            self.before[before] = Some(Link { item: after, by, same });
        }
        if !keeps.after {
            self.part_after(after);
            self.after[after] = Some(Link { item: before, by, same });
        }
    }

    /// Joins two items that nobody can tell apart.
    pub fn join_alike(&mut self, before: usize, after: usize) {
        self.join_as(before, after, true);
    }

    fn join_as(&mut self, before: usize, after: usize, same: bool) {
        let by = self.way(before, after);
        self.before[before] = Some(Link { item: after, by, same });
        self.after[after] = Some(Link { item: before, by, same });
    }

    /// Whether two words that say something else are written in the same way.
    pub fn same_writing(&self, before: usize, after: usize, is_loose: bool) -> bool {
        let (old, new) = (self.sides.before, self.sides.after);
        let (Some(a), Some(b)) = (old.word(before), new.word(after)) else { return false };
        let drawings = (&old.page(before).drawing, &new.page(after).drawing);
        look::same_writing((drawings.0, &a.elements), (drawings.1, &b.elements), &self.letters, is_loose)
    }

    /// Makes words partners that say something else and mean the same. A number that got wider may have
    /// kept its end and not its start. Those of one side may keep the partners they have elsewhere.
    pub fn join_numbers(&mut self, before: &[usize], after: &[usize], keeps: Sides<bool>) {
        let (Some(first), Some(last)) = (before.first().zip(after.first()), before.last().zip(after.last()))
        else {
            return;
        };
        let start = self.way(*first.0, *first.1);
        let ends = (self.sides.before.word(*last.0), self.sides.after.word(*last.1));
        let end = ends.0.zip(ends.1).map_or(start, |(old, new)| apart(old.end, new.end));
        let by = if far(end) < far(start) { end } else { start };
        if !keeps.before {
            before.iter().for_each(|item| self.part_before(*item));
        }
        if !keeps.after {
            after.iter().for_each(|item| self.part_after(*item));
        }
        for (n, item) in before.iter().enumerate().filter(|_| !keeps.before) {
            self.before[*item] = Some(Link { item: after[n.min(after.len() - 1)], by, same: true });
        }
        for (n, item) in after.iter().enumerate().filter(|_| !keeps.after) {
            self.after[*item] = Some(Link { item: before[n.min(before.len() - 1)], by, same: true });
        }
    }

    /// Joins the pieces of a line that looks the same as a whole, each to one that covers it. Several
    /// pieces may have the same partner, so what comes from before is given apart from the way back.
    pub fn join_parts(&mut self, ahead: &[(usize, usize)], back: &[(usize, usize)], by: [f32; 2]) {
        for (before, after) in ahead {
            self.before[*before] = Some(Link { item: *after, by, same: true });
        }
        for (before, after) in back {
            self.after[*after] = Some(Link { item: *before, by, same: true });
        }
    }

    /// Takes the partner of an earlier item, and that one's.
    pub fn part_before(&mut self, before: usize) {
        if let Some(link) = self.before[before].take() {
            self.after[link.item].take_if(|back| back.item == before);
        }
    }

    /// The same for a later item.
    pub fn part_after(&mut self, after: usize) {
        if let Some(link) = self.after[after].take() {
            self.before[link.item].take_if(|ahead| ahead.item == after);
        }
    }

    /// The page the partner of an earlier item stands on, with its shift.
    pub fn target(&self, before: usize) -> Option<(usize, [f32; 2])> {
        self.before[before].map(|link| (self.sides.after.items[link.item].page, link.by))
    }
}
