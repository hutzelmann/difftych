//! From the levels of single items to the boxes of a page.

use difftych_model::{Rect, Word};

use std::collections::BTreeSet;

use super::items::{Side, is_drawn};
use super::links::alike;
use super::pieces::{self, Piece};
use crate::Level;
use crate::result::Region;

/// Parts of a drawing that are no further apart belong together, in pt.
const TOUCH: f32 = 4.0;
const ALONG: f32 = 12.0;
/// The highest box that counts as a line of text, in pt.
const LINE: f32 = 40.0;
/// Marks that nearly touch become one unless it covers much that has no mark.
const NEAR: f32 = 3.0;
const FILLED: f32 = 1.35;
/// Shifts that differ by less are told as one, in pt.
const SAME: f32 = 0.1;

/// What is said of one item on a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub level: Level,
    pub by: Option<[f32; 2]>,
    /// From 1, as in the result.
    pub other_page: Option<usize>,
}

impl Mark {
    pub const NONE: Self = Self { level: Level::Unchanged, by: None, other_page: None };
    pub const CHANGED: Self = Self { level: Level::Changed, by: None, other_page: None };

    fn is_like(&self, other: &Self) -> bool {
        let same_way = match (self.by, other.by) {
            (Some(a), Some(b)) => alike(a, b, SAME),
            (a, b) => a.is_none() && b.is_none(),
        };
        self.level == other.level && self.other_page == other.other_page && same_way
    }

    fn of(region: &Region) -> Self {
        Self { level: region.level, by: region.by, other_page: region.other_page }
    }

    fn region(&self, area: Rect) -> Region {
        Region { area, level: self.level, by: self.by, other_page: self.other_page }
    }
}

/// The boxes of one page. `mark` gives what is said of each item.
pub fn regions(side: &Side<'_>, page: usize, mark: impl Fn(usize) -> Mark, spots: Vec<Rect>) -> Vec<Region> {
    let marks: Vec<(usize, Mark)> = side.on(page).map(|i| (i, mark(i))).collect();
    let signs = lines_of_signs(side, page);
    let mut regions = words(side, &marks, &signs);
    regions.extend(drawings(side, &marks, &signs));
    join_changed(side, &marks, &mut regions);
    regions.extend(slanted(side, &marks, &signs));
    regions.extend(spots.into_iter().map(|area| Mark::CHANGED.region(area)));
    if let Some(page) = side.pages.get(&page) {
        let frame = page.drawing.frame;
        let cut = |mut region: Region| {
            region.area = region.area.intersection(&frame)?;
            Some(region)
        };
        regions = regions.into_iter().filter_map(cut).collect();
    }
    regions.sort_by(|a, b| {
        let key =
            |region: &Region| [region.area.top, region.area.left, region.area.bottom, region.area.right];
        let (a, b) = (key(a), key(b));
        a.iter()
            .zip(&b)
            .map(|(a, b)| a.total_cmp(b))
            .find(|order| order.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    regions
}

/// The words of lines that hold nothing but signs without a meaning as text, such as the upper half of
/// a circle. Their boxes are those of a drawing. Slanted ones are left to their letters: the font of a
/// stamp may not say what its letters mean.
fn lines_of_signs(side: &Side<'_>, page: usize) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    for first in side.on(page).filter(|i| side.items[*i].is_word() && side.items[*i].place.starts_line) {
        let line: Vec<usize> = std::iter::successors(Some(first), |i| next_in_line(side, *i)).collect();
        let is_sign = |word: &Word| is_drawn(word) && !pieces::is_slanted(word);
        if line.iter().all(|i| side.word(*i).is_some_and(is_sign)) {
            found.extend(line);
        }
    }
    found
}

fn next_in_line(side: &Side<'_>, item: usize) -> Option<usize> {
    side.items[item].place.next.filter(|next| !side.items[*next].place.starts_line)
}

/// The first words of all lines that are slanted, or of all others, without those made of signs.
fn line_starts(
    side: &Side<'_>,
    marks: &[(usize, Mark)],
    signs: &BTreeSet<usize>,
    is_slanted: bool,
) -> Vec<usize> {
    let starts = |i: &usize| {
        side.items[*i].place.starts_line
            && !signs.contains(i)
            && side.word(*i).is_some_and(|word| pieces::is_slanted(word) == is_slanted)
    };
    marks.iter().map(|(i, _)| *i).filter(starts).collect()
}

/// Letters of slanted text with the same mark share a box only as far as it stays close to them.
fn slanted(side: &Side<'_>, marks: &[(usize, Mark)], signs: &BTreeSet<usize>) -> Vec<Region> {
    let Some(start) = marks.first().map(|(first, _)| *first) else { return Vec::new() };
    let mut found: Vec<Region> = Vec::new();
    for first in line_starts(side, marks, signs, true) {
        let mut open: Option<(Piece, Mark)> = None;
        for i in std::iter::successors(Some(first), |i| next_in_line(side, *i)) {
            let (mark, Some(word)) = (marks[i - start].1, side.word(i)) else { continue };
            for piece in pieces::pieces(side, i) {
                if open.as_mut().is_some_and(|(last, like)| mark.is_like(like) && last.take(&piece, word)) {
                    continue;
                }
                found.extend(open.replace((piece, mark)).map(|(piece, mark)| mark.region(piece.area)));
            }
        }
        found.extend(open.map(|(piece, mark)| mark.region(piece.area)));
    }
    found.retain(|region| region.level != Level::Unchanged);
    found
}

/// Neighbours in a line with the same mark share a box.
fn words(side: &Side<'_>, marks: &[(usize, Mark)], signs: &BTreeSet<usize>) -> Vec<Region> {
    let Some(start) = marks.first().map(|(first, _)| *first) else { return Vec::new() };
    let mut found = Vec::new();
    for first in line_starts(side, marks, signs, false) {
        let mut open: Option<Region> = None;
        let mut last = Mark::NONE;
        for i in std::iter::successors(Some(first), |i| next_in_line(side, *i)) {
            let mark = marks[i - start].1;
            let area = side.items[i].area;
            match &mut open {
                Some(region) if mark.is_like(&last) => region.area = region.area.union(&area),
                _ => {
                    found.extend(open.take());
                    open = (mark.level != Level::Unchanged).then(|| mark.region(area));
                    last = mark;
                }
            }
        }
        found.extend(open);
    }
    found
}

/// Parts of a drawing with the same mark share a box, if nothing with another mark is inside.
fn drawings(side: &Side<'_>, marks: &[(usize, Mark)], signs: &BTreeSet<usize>) -> Vec<Region> {
    let marked = |(i, mark): &&(usize, Mark)| {
        (!side.items[*i].is_word() || signs.contains(i)) && mark.level != Level::Unchanged
    };
    let mut order: Vec<&(usize, Mark)> = marks.iter().filter(marked).collect();
    order.sort_by(|a, b| {
        let key = |i: usize| (side.items[i].area.top, side.items[i].area.left);
        let ((top, left), (other_top, other_left)) = (key(a.0), key(b.0));
        top.total_cmp(&other_top).then(left.total_cmp(&other_left)).then(a.0.cmp(&b.0))
    });
    let mut regions: Vec<Region> = Vec::new();
    for (i, mark) in order {
        let mut region = mark.region(side.items[*i].area);
        // What moved together may be told as one also when it does not touch.
        let touch = if mark.level == Level::Shifted { ALONG } else { TOUCH };
        while let Some(found) = regions.iter().rposition(|other| {
            mark.is_like(&Mark::of(other))
                && other.area.grown(touch).intersection(&region.area).is_some()
                && !holds_other(side, marks, mark, [&other.area, &region.area])
        }) {
            region.area = region.area.union(&regions.swap_remove(found).area);
        }
        regions.push(region);
    }
    regions
}

/// Whether the box around two boxes takes in something with another mark that neither of them has.
fn holds_other(side: &Side<'_>, marks: &[(usize, Mark)], mark: &Mark, [a, b]: [&Rect; 2]) -> bool {
    let all = a.union(b);
    marks.iter().any(|(i, other)| {
        let inside = &side.items[*i].area;
        let middle = Rect::around([inside.middle()]).unwrap_or(*inside);
        !other.is_like(mark)
            && all.contains(&middle, 0.0)
            && !a.contains(&middle, 0.0)
            && !b.contains(&middle, 0.0)
    })
}

/// Joins changed boxes that nearly touch, such as words and the line below them, and what stands
/// beside changed words in their line, such as a bullet.
fn join_changed(side: &Side<'_>, marks: &[(usize, Mark)], regions: &mut Vec<Region>) {
    let size = |area: &Rect| (area.width() + 0.5) * (area.height() + 0.5);
    let fits = |a: &Rect, b: &Rect| {
        let high = a.height().max(b.height());
        let in_line = a.top.max(b.top) + 0.8 * a.height().min(b.height()) <= a.bottom.min(b.bottom);
        let beside = in_line && (a.left - b.right).max(b.left - a.right) <= high;
        let touch = a.grown(NEAR).intersection(b).is_some();
        let filled = size(&a.union(b)) <= FILLED * size(a).max(size(b));
        (touch && filled || beside && high <= LINE) && !holds_other(side, marks, &Mark::CHANGED, [a, b])
    };
    let mut done: Vec<Region> = Vec::new();
    for mut region in regions.drain(..) {
        if region.level == Level::Changed {
            while let Some(found) =
                done.iter().position(|other| other.level == Level::Changed && fits(&other.area, &region.area))
            {
                region.area = region.area.union(&done.swap_remove(found).area);
            }
        }
        done.push(region);
    }
    *regions = done;
}
