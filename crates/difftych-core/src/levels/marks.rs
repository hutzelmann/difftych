//! Which items count as changed beyond those without a partner, and which differences of a drawing
//! only follow from others and get no mark.

use std::collections::{BTreeSet, HashSet};

use difftych_model::{Content, Mode, Point, Rect, Segment};

use super::bars::{Bars, is_level};
use super::borders::{Borders, Grown};
use super::items::Side;
use super::links::{Link, Links, alike, far};
use super::order;
use crate::look;
use crate::result::Sides;

/// The edges of a frame that grew move alike up to so much, in pt.
const NEAR: f32 = 0.15;
/// Pages with more pairs of a removed and a new drawing are not searched for frames that grew.
const MOST: usize = 250_000;
/// Nobody sees that a drawing is larger or smaller by so little, in pt.
const UNSEEN: f32 = 1.0;
/// A thing with a smaller side is a line.
pub const THIN: f32 = 3.0;
/// So near to a thing a connector ends that leads to it. Its head stands in between.
const REACH: f32 = 14.0;
/// The parts of a line under words have gaps up to this, in pt.
const DASH: f32 = 4.0;
/// Where a line under or through a word may stand, in em below its baseline.
const LINED: [f32; 2] = [-0.55, 0.4];
/// How far such a line may reach beyond the words, in em. The lines of a table go further.
const BEYOND: f32 = 0.45;
/// The highest bar that belongs to one line of text, in em.
const BAR: f32 = 1.9;
/// So much of a word must have the line or bar.
const COVERED: f32 = 0.6;

/// How far the edges of a drawing moved: the first and the last one, across and down.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    across: [f32; 2],
    down: [f32; 2],
}

impl Stretch {
    fn growth(&self) -> f32 {
        (self.across[1] - self.across[0]).abs().max((self.down[1] - self.down[0]).abs())
    }

    /// Whether only the length of a level line can have changed, not its thickness.
    fn is_level(&self) -> bool {
        (self.down[1] - self.down[0]).abs() <= NEAR
    }
}

pub struct Marks {
    pub changed: Sides<Vec<bool>>,
    /// Differs, but only because of something else that has a mark.
    pub quiet: Sides<Vec<bool>>,
    /// Frames and lines that grew with their content, before and after.
    pub grown: Vec<(usize, usize)>,
    /// Tables that grew with their content: their pages, and the boxes around them.
    pub tables: Vec<((usize, usize), Sides<Rect>)>,
}

impl Marks {
    pub fn new(links: &Links<'_, '_>, borders: &Borders, pairs: &[(usize, usize)]) -> Self {
        let changed =
            |links: &[Option<Link>]| links.iter().map(|link| link.is_none_or(|link| !link.same)).collect();
        let mut marks = Self {
            changed: Sides { before: changed(&links.before), after: changed(&links.after) },
            quiet: Sides { before: vec![false; links.before.len()], after: vec![false; links.after.len()] },
            grown: Vec::new(),
            tables: Vec::new(),
        };
        borders.grown.iter().for_each(|grown| marks.table(links, grown));
        for pair in pairs {
            marks.stretched(links, borders, *pair);
            for (before, after) in order::turned(links, *pair) {
                (marks.changed.before[before], marks.changed.after[after]) = (true, true);
            }
        }
        marks.lined(links);
        marks
    }

    /// Finds frames and lines that grew with changed words, then the connectors that lead to them or to
    /// something else that moved.
    fn stretched(&mut self, links: &Links<'_, '_>, borders: &Borders, (i, j): (usize, usize)) {
        let (before, after) = (links.sides.before, links.sides.after);
        let fits = fits(links, borders, (i, j));
        if fits.is_empty() {
            return;
        }
        let mut moved: Vec<(Rect, Stretch)> = Vec::new();
        let bars = Bars::new(links, (i, j));
        for (a, b, stretch) in &fits {
            let changed = [&self.changed.before[..], &self.changed.after[..]];
            if self.is_open(*a, *b) && stretch.is_level() && bars.grew(links, (*a, *b), changed) {
                self.hush(*a, *b);
                self.grown.push((*a, *b));
                continue;
            }
            let (old, new) = (&before.items[*a].area, &after.items[*b].area);
            let is_frame = |area: &Rect| area.width().min(area.height()) > THIN;
            let grew = is_frame(old)
                && is_frame(new)
                && self.is_open(*a, *b)
                && (self.holds_change(before, i, &self.changed.before, old)
                    || self.holds_change(after, j, &self.changed.after, new));
            if grew {
                self.hush(*a, *b);
                self.grown.push((*a, *b));
                moved.push((*old, *stretch));
            }
        }
        for item in before.on(i) {
            if let Some(link) = links.before[item].filter(|link| after.items[link.item].page == j) {
                let [x, y] = link.by;
                moved.push((before.items[item].area, Stretch { across: [x, x], down: [y, y] }));
            }
        }
        for (a, b, _) in &fits {
            if self.is_open(*a, *b)
                && !bars.divide((*a, *b))
                && leads(&ends((before, *a), (after, *b)), &moved)
            {
                self.hush(*a, *b);
            }
        }
    }

    /// The borders of a table that grew with changed words get no mark, but the table gets a note.
    fn table(&mut self, links: &Links<'_, '_>, grown: &Grown) {
        let (sides, (i, j)) = (links.sides, grown.pages);
        if self.holds_change(sides.before, i, &self.changed.before, &grown.tables.before)
            || self.holds_change(sides.after, j, &self.changed.after, &grown.tables.after)
        {
            for piece in &grown.pieces.before {
                (self.quiet.before[*piece], self.changed.before[*piece]) = (true, false);
            }
            for piece in &grown.pieces.after {
                (self.quiet.after[*piece], self.changed.after[*piece]) = (true, false);
            }
            self.tables.push((grown.pages, grown.tables));
        }
    }

    fn is_open(&self, before: usize, after: usize) -> bool {
        !self.quiet.before[before] && !self.quiet.after[after]
    }

    fn hush(&mut self, before: usize, after: usize) {
        (self.quiet.before[before], self.quiet.after[after]) = (true, true);
        (self.changed.before[before], self.changed.after[after]) = (false, false);
    }

    fn holds_change(&self, side: &Side<'_>, page: usize, changed: &[bool], area: &Rect) -> bool {
        side.on(page)
            .any(|i| side.items[i].is_word() && changed[i] && area.contains(&side.items[i].area, 1.0))
    }

    /// Words that got or lost a line under or through them, or a bar behind them, look different.
    fn lined(&mut self, links: &Links<'_, '_>) {
        let old = lined(links.sides.before, &self.changed.before);
        let new = lined(links.sides.after, &self.changed.after);
        for word in old {
            self.changed.before[word] = true;
            if let Some(link) = links.before[word] {
                self.changed.after[link.item] = true;
            }
        }
        for word in new {
            self.changed.after[word] = true;
            if let Some(link) = links.after[word] {
                self.changed.before[link.item] = true;
            }
        }
    }
}

/// Joins drawings that only became a little larger or smaller.
pub fn join_resized(links: &mut Links<'_, '_>, borders: &Borders, pairs: &[(usize, usize)]) {
    for pair in pairs {
        for (a, b, stretch) in fits(links, borders, *pair) {
            if stretch.growth() <= UNSEEN && links.is_free(a, b) {
                links.join_alike(a, b);
            }
        }
    }
}

/// Drawings without a partner that can be the same one in another size, those that moved least first.
fn fits(links: &Links<'_, '_>, borders: &Borders, (i, j): (usize, usize)) -> Vec<(usize, usize, Stretch)> {
    let (before, after) = (links.sides.before, links.sides.after);
    let free = |side: &Side<'_>, page: usize, found: &[Option<Link>], own: &HashSet<usize>| -> Vec<usize> {
        let is_free = |i: &usize| found[*i].is_none() && !side.items[*i].is_word() && !own.contains(i);
        side.on(page).filter(is_free).collect()
    };
    let old = free(before, i, &links.before, &borders.own.before);
    let new = free(after, j, &links.after, &borders.own.after);
    // So many drawings that all changed are no frames around text.
    if old.len() * new.len() > MOST {
        return Vec::new();
    }
    let mut fits = Vec::new();
    for (a, b) in old.iter().flat_map(|a| new.iter().map(move |b| (*a, *b))) {
        if let Some(stretch) = stretch((before, a), (after, b)) {
            let moved: f32 = stretch.across.iter().chain(&stretch.down).map(|by| by.abs()).sum();
            fits.push((moved, (a, b, stretch)));
        }
    }
    fits.sort_by(|(far, a), (other, b)| far.total_cmp(other).then((a.0, a.1).cmp(&(b.0, b.1))));
    fits.into_iter().map(|(_, fit)| fit).collect()
}

/// How the edges of a drawing moved, if the later one is the earlier one made larger or smaller.
fn stretch(before: (&Side<'_>, usize), after: (&Side<'_>, usize)) -> Option<Stretch> {
    let points = points(before, after)?;
    let axis = |pick: fn(&Point) -> f32| -> Option<[f32; 2]> {
        let mut steps: Vec<(f32, f32)> = points.iter().map(|(a, b)| (pick(a), pick(b) - pick(a))).collect();
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (first, last) = (steps.first()?.1, steps.last()?.1);
        let up = if last >= first { 1.0 } else { -1.0 };
        let mut most = f32::MIN;
        let even = steps.iter().all(|(_, by)| {
            let fits = up * by >= most - NEAR;
            most = most.max(up * by);
            fits
        });
        even.then_some([first, last])
    };
    Some(Stretch { across: axis(|point| point.x)?, down: axis(|point| point.y)? })
}

/// The points of two drawings with the same parts, side by side.
fn points(before: (&Side<'_>, usize), after: (&Side<'_>, usize)) -> Option<Vec<(Point, Point)>> {
    let (old, new) = (before.0.elements(before.1), after.0.elements(after.1));
    if old.len() != new.len() {
        return None;
    }
    let mut points = Vec::new();
    for (a, b) in old.into_iter().zip(new) {
        let (Content::Path { shape: x, .. }, Content::Path { shape: y, .. }) = (&a.content, &b.content)
        else {
            return None;
        };
        if x.0.len() != y.0.len() || !look::same_style(a, b) {
            return None;
        }
        for pair in x.0.iter().zip(&y.0) {
            match pair {
                (Segment::Move(a), Segment::Move(b)) | (Segment::Line(a), Segment::Line(b)) => {
                    points.push((*a, *b));
                }
                (Segment::Quad(a, b), Segment::Quad(c, d)) => points.extend([(*a, *c), (*b, *d)]),
                (Segment::Cubic(a, b, c), Segment::Cubic(d, e, f)) => {
                    points.extend([(*a, *d), (*b, *e), (*c, *f)]);
                }
                (Segment::Close, Segment::Close) => {}
                _ => return None,
            }
        }
    }
    Some(points)
}

/// The two ends of an open line with their ways.
fn ends(before: (&Side<'_>, usize), after: (&Side<'_>, usize)) -> Vec<(Point, [f32; 2])> {
    let open = before.0.elements(before.1).iter().all(|element| match &element.content {
        Content::Path { shape, mode: Mode::Stroke(_) } => !shape.0.contains(&Segment::Close),
        _ => false,
    });
    let points = points(before, after).filter(|_| open).unwrap_or_default();
    let way = |(a, b): &(Point, Point)| (*a, [b.x - a.x, b.y - a.y]);
    points.first().into_iter().chain(points.last()).map(way).collect()
}

/// Whether each end of a line that moved went the way of something it leads to.
fn leads(ends: &[(Point, [f32; 2])], moved: &[(Rect, Stretch)]) -> bool {
    let follows = |(end, by): &(Point, [f32; 2])| {
        far(*by) < NEAR
            || moved.iter().any(|(area, stretch)| {
                // Of a frame that grew the nearest edge counts.
                let nearest = |ways: [f32; 2], at: f32, from: f32, to: f32| {
                    if at - from < to - at { ways[0] } else { ways[1] }
                };
                let across = nearest(stretch.across, end.x, area.left, area.right);
                let down = nearest(stretch.down, end.y, area.top, area.bottom);
                area.grown(REACH).contains(&Rect::new(end.x, end.y, end.x, end.y), 0.0)
                    && (0.0..=1.0).contains(&share(*by, [across, down]))
            })
    };
    ends.len() == 2 && ends.iter().all(follows)
}

/// 0 or 1 when a way is a part of another one: an end that stands beside the middle of an edge
/// moves by a part of what its corners do. Else 2.
fn share(way: [f32; 2], whole: [f32; 2]) -> f32 {
    let inside = |way: f32, whole: f32| {
        way * whole >= 0.0 && way.abs() <= whole.abs() + 2.0 * NEAR || way.abs() <= NEAR
    };
    if alike(way, whole, 2.0 * NEAR) {
        1.0
    } else if inside(way[0], whole[0]) && inside(way[1], whole[1]) {
        0.0
    } else {
        2.0
    }
}

/// The words with a changed line or bar.
fn lined(side: &Side<'_>, changed: &[bool]) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    for page in side.pages() {
        let drawn: Vec<usize> = side.on(page).filter(|i| changed[*i] && !side.items[*i].is_word()).collect();
        if drawn.is_empty() {
            continue;
        }
        let words: Vec<usize> = side.on(page).filter(|i| side.items[*i].is_word()).collect();
        for line in lines(side, &drawn) {
            found.extend(on_line(side, &words, &line));
        }
        for bar in drawn.iter().filter(|i| is_filled(side, **i)) {
            let area = side.items[*bar].area;
            found.extend(words.iter().copied().filter(|i| {
                side.word(*i).is_some_and(|word| {
                    let middle = word.origin.y - 0.3 * word.size;
                    area.height() > THIN
                        && area.height() <= BAR * word.size
                        && (area.top..=area.bottom).contains(&middle)
                        && covered(&area, &side.items[*i].area) >= COVERED
                })
            }));
        }
    }
    found
}

fn is_filled(side: &Side<'_>, item: usize) -> bool {
    let filled = |mode: &Mode| matches!(mode, Mode::Fill(_));
    side.elements(item)
        .iter()
        .all(|element| matches!(&element.content, Content::Path { mode, .. } if filled(mode)))
}

/// The share of a word that lies below or above an area.
fn covered(area: &Rect, word: &Rect) -> f32 {
    let common = area.right.min(word.right) - area.left.max(word.left);
    if word.width() > 0.0 { common / word.width() } else { 0.0 }
}

/// Level lines, with short strokes in a row as one.
fn lines(side: &Side<'_>, drawn: &[usize]) -> Vec<Rect> {
    let mut thin: Vec<Rect> = drawn.iter().map(|i| side.items[*i].area).filter(is_level).collect();
    thin.sort_by(|a, b| {
        let level = |area: &Rect| (area.top * 2.0).round();
        level(a).total_cmp(&level(b)).then(a.left.total_cmp(&b.left))
    });
    let mut lines: Vec<Rect> = Vec::new();
    for area in thin {
        match lines.last_mut() {
            Some(last) if (last.top - area.top).abs() < 1.0 && area.left - last.right <= DASH => {
                *last = last.union(&area);
            }
            _ => lines.push(area),
        }
    }
    lines
}

fn on_line(side: &Side<'_>, words: &[usize], line: &Rect) -> Vec<usize> {
    let has = |i: &usize| {
        side.word(*i).is_some_and(|word| {
            let below = ((line.top + line.bottom) / 2.0 - word.origin.y) / word.size;
            (LINED[0]..=LINED[1]).contains(&below) && covered(line, &side.items[*i].area) >= COVERED
        })
    };
    let found: Vec<usize> = words.iter().copied().filter(has).collect();
    let around = found.iter().map(|i| side.items[*i].area).reduce(|all, area| all.union(&area));
    let size = found.iter().filter_map(|i| side.word(*i)).map(|word| word.size).fold(0.0, f32::max);
    let short = around.is_some_and(|words| {
        line.left >= words.left - BEYOND * size && line.right <= words.right + BEYOND * size
    });
    if short { found } else { Vec::new() }
}
