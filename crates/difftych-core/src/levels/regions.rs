//! From the levels of single items to the boxes of a page.

use difftych_model::{Content, Rect, Word};

use std::collections::BTreeSet;

use super::items::{Side, is_drawn};
use super::links::alike;
use super::pieces::{self, Piece};
use super::rows;
use super::tints::Lit;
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

/// An item, or some letters of a word that follow each other and have a mark of their own.
struct Part {
    item: usize,
    area: Rect,
    mark: Mark,
    /// Their places in the drawing; none for a whole item.
    letters: Vec<usize>,
}

/// The parts of one page in the order of its items.
struct Parts(Vec<Part>);

impl Parts {
    fn of(&self, item: usize) -> &[Part] {
        let start = self.0.partition_point(|part| part.item < item);
        let end = start + self.0[start..].partition_point(|part| part.item == item);
        &self.0[start..end]
    }
}

/// The boxes of one page. `mark` gives what is said of each item, but for the letters in `lit`: these are
/// changed.
pub fn regions(
    side: &Side<'_>,
    page: usize,
    (mark, lit): (impl Fn(usize) -> Mark, &Lit),
    spots: Vec<Rect>,
) -> Vec<Region> {
    let parts = |item: usize| match lit.get(&item) {
        Some(lit) => divided(side, item, mark(item), lit),
        None => vec![Part { item, area: side.items[item].area, mark: mark(item), letters: Vec::new() }],
    };
    let marks = Parts(side.on(page).flat_map(parts).collect());
    let signs = lines_of_signs(side, page);
    let mut regions = words(side, side.on(page), &marks, &signs);
    regions.extend(drawings(side, &marks, &signs));
    join_changed(&marks, &mut regions);
    regions.extend(slanted(side, side.on(page), &marks, &signs));
    regions.extend(spots.into_iter().map(|area| Mark::CHANGED.region(area)));
    if let Some(page) = side.read.get(&page) {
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

/// The parts of a word some letters of which are changed.
fn divided(side: &Side<'_>, item: usize, mark: Mark, lit: &BTreeSet<usize>) -> Vec<Part> {
    let letters = side.indices(item);
    let parts = letters.chunk_by(|a, b| lit.contains(a) == lit.contains(b));
    let part = |letters: &[usize]| Part {
        item,
        area: area_of(side, item, letters),
        mark: if lit.contains(&letters[0]) { Mark::CHANGED } else { mark },
        letters: letters.to_vec(),
    };
    parts.map(part).collect()
}

/// The box of some letters of a word: as high as the word, and as wide as they are.
fn area_of(side: &Side<'_>, item: usize, letters: &[usize]) -> Rect {
    let whole = side.items[item].area;
    let elements = &side.page(item).drawing.elements;
    let boxes = letters.iter().filter_map(|index| match &elements[*index].content {
        Content::Glyph(glyph) => {
            let way = Rect::around([glyph.origin, glyph.end])?;
            Some(if glyph.outline.ink.is_some() { way.union(&elements[*index].ink) } else { way })
        }
        _ => None,
    });
    let Some(own) = boxes.reduce(|all, one| all.union(&one)) else { return whole };
    let is_level = side.word(item).is_none_or(|word| {
        let way = rows::direction(word);
        way.x.abs() >= way.y.abs()
    });
    let area = if is_level {
        Rect::new(own.left, whole.top, own.right, whole.bottom)
    } else {
        Rect::new(whole.left, own.top, whole.right, own.bottom)
    };
    area.intersection(&whole).unwrap_or(whole)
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
    page: std::ops::Range<usize>,
    signs: &BTreeSet<usize>,
    is_slanted: bool,
) -> Vec<usize> {
    let starts = |i: &usize| {
        side.items[*i].place.starts_line
            && !signs.contains(i)
            && side.word(*i).is_some_and(|word| pieces::is_slanted(word) == is_slanted)
    };
    page.filter(starts).collect()
}

/// Letters of slanted text with the same mark share a box only as far as it stays close to them.
fn slanted(
    side: &Side<'_>,
    page: std::ops::Range<usize>,
    marks: &Parts,
    signs: &BTreeSet<usize>,
) -> Vec<Region> {
    let mut found: Vec<Region> = Vec::new();
    for first in line_starts(side, page, signs, true) {
        let mut open: Option<(Piece, Mark)> = None;
        for i in std::iter::successors(Some(first), |i| next_in_line(side, *i)) {
            let Some(word) = side.word(i) else { continue };
            let pieces = |part: &Part| match &part.letters[..] {
                [] => pieces::pieces(side, i),
                letters => pieces::pieces_of(side, i, letters),
            };
            let all =
                marks.of(i).iter().flat_map(|part| pieces(part).into_iter().map(|one| (one, part.mark)));
            for (piece, mark) in all {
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
fn words(
    side: &Side<'_>,
    page: std::ops::Range<usize>,
    marks: &Parts,
    signs: &BTreeSet<usize>,
) -> Vec<Region> {
    let mut found = Vec::new();
    for first in line_starts(side, page, signs, false) {
        let mut open: Option<Region> = None;
        let mut last = Mark::NONE;
        let line = std::iter::successors(Some(first), |i| next_in_line(side, *i));
        for Part { area, mark, .. } in line.flat_map(|i| marks.of(i)) {
            match &mut open {
                Some(region) if mark.is_like(&last) => region.area = region.area.union(area),
                _ => {
                    found.extend(open.take());
                    open = (mark.level != Level::Unchanged).then(|| mark.region(*area));
                    last = *mark;
                }
            }
        }
        found.extend(open);
    }
    found
}

/// Parts of a drawing with the same mark share a box, if nothing with another mark is inside.
fn drawings(side: &Side<'_>, marks: &Parts, signs: &BTreeSet<usize>) -> Vec<Region> {
    let marked = |part: &&Part| {
        (!side.items[part.item].is_word() || signs.contains(&part.item))
            && part.mark.level != Level::Unchanged
    };
    let mut order: Vec<&Part> = marks.0.iter().filter(marked).collect();
    order.sort_by(|a, b| {
        let down = a.area.top.total_cmp(&b.area.top);
        down.then(a.area.left.total_cmp(&b.area.left)).then(a.item.cmp(&b.item))
    });
    let mut regions: Vec<Region> = Vec::new();
    for Part { area, mark, .. } in order {
        let mut region = mark.region(*area);
        // What moved together may be told as one also when it does not touch.
        let touch = if mark.level == Level::Shifted { ALONG } else { TOUCH };
        while let Some(found) = regions.iter().rposition(|other| {
            mark.is_like(&Mark::of(other))
                && other.area.grown(touch).intersection(&region.area).is_some()
                && !holds_other(marks, mark, [&other.area, &region.area])
        }) {
            region.area = region.area.union(&regions.swap_remove(found).area);
        }
        regions.push(region);
    }
    regions
}

/// Whether the box around two boxes takes in something with another mark that neither of them has.
fn holds_other(marks: &Parts, mark: &Mark, [a, b]: [&Rect; 2]) -> bool {
    let all = a.union(b);
    marks.0.iter().any(|part| {
        let middle = Rect::around([part.area.middle()]).unwrap_or(part.area);
        !part.mark.is_like(mark)
            && all.contains(&middle, 0.0)
            && !a.contains(&middle, 0.0)
            && !b.contains(&middle, 0.0)
    })
}

/// Joins changed boxes that nearly touch, such as words and the line below them, and what stands
/// beside changed words in their line, such as a bullet.
fn join_changed(marks: &Parts, regions: &mut Vec<Region>) {
    let size = |area: &Rect| (area.width() + 0.5) * (area.height() + 0.5);
    let fits = |a: &Rect, b: &Rect| {
        let high = a.height().max(b.height());
        let in_line = a.top.max(b.top) + 0.8 * a.height().min(b.height()) <= a.bottom.min(b.bottom);
        let beside = in_line && (a.left - b.right).max(b.left - a.right) <= high;
        let touch = a.grown(NEAR).intersection(b).is_some();
        let filled = size(&a.union(b)) <= FILLED * size(a).max(size(b));
        (touch && filled || beside && high <= LINE) && !holds_other(marks, &Mark::CHANGED, [a, b])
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
