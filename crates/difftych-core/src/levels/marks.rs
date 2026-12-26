//! Which items count as changed beyond those without a partner, and which differences of a drawing
//! only follow from others and get no mark.

use std::collections::{BTreeSet, HashSet};

use difftych_model::{Content, Mode, Point, Rect, Segment};

use super::bars::Bars;
use super::borders::{Borders, Grown};
use super::dress::{self, Way};
use super::highlights;
use super::items::Side;
use super::links::{Link, Links, alike, far};
use super::order;
use super::stripes::Stripes;
use super::underlines::Underlines;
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
    /// Lines at words that got longer or shorter with them and broke elsewhere or are drawn in pieces.
    pub lines: Vec<((usize, usize), Sides<Rect>)>,
    /// Tables that grew with their content: their pages, and the boxes around them.
    pub tables: Vec<((usize, usize), Sides<Rect>)>,
    /// Pages with a striped table whose rows got the other ground.
    pub alternate: BTreeSet<(usize, usize)>,
    /// The grounds of single cells: the note of their table speaks for them.
    pub cells: Sides<HashSet<usize>>,
}

impl Marks {
    pub fn new(
        links: &Links<'_, '_>,
        borders: &Borders,
        (stripes, lines): (Stripes, Underlines),
        pairs: &[(usize, usize)],
    ) -> Self {
        let changed =
            |links: &[Option<Link>]| links.iter().map(|link| link.is_none_or(|link| !link.same)).collect();
        let mut marks = Self {
            changed: Sides { before: changed(&links.before), after: changed(&links.after) },
            quiet: Sides { before: vec![false; links.before.len()], after: vec![false; links.after.len()] },
            grown: Vec::new(),
            lines: lines.grown,
            tables: Vec::new(),
            alternate: stripes.alternate,
            cells: stripes.cells,
        };
        borders.grown.iter().for_each(|grown| marks.table(links, grown));
        marks.tables.extend(stripes.grown);
        marks.hush_all(&borders.continued);
        for item in stripes.quiet.before.into_iter().chain(lines.quiet.before) {
            (marks.quiet.before[item], marks.changed.before[item]) = (true, false);
        }
        for item in stripes.quiet.after.into_iter().chain(lines.quiet.after) {
            (marks.quiet.after[item], marks.changed.after[item]) = (true, false);
        }
        for pair in pairs {
            marks.stretched(links, borders, *pair);
            for (before, after) in order::turned(links, *pair, &lines.at_ends) {
                (marks.changed.before[before], marks.changed.after[after]) = (true, true);
            }
        }
        highlights::mark(links, &mut marks.changed, &marks.quiet);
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

    /// The borders of a table that grew with changed words, or with rows that came or went, get no mark,
    /// but the table gets a note.
    fn table(&mut self, links: &Links<'_, '_>, grown: &Grown) {
        let sides = links.sides;
        let holds = |side: &Side<'_>, changed: &[bool], parts: &[(usize, Rect)]| {
            parts.iter().any(|(page, area)| self.holds_change(side, *page, changed, area))
        };
        let (before, after) = ((grown.pages.0, &grown.tables.before), (grown.pages.1, &grown.tables.after));
        if holds(sides.before, &self.changed.before, &grown.parts.before)
            || holds(sides.after, &self.changed.after, &grown.parts.after)
            || is_elsewhere((sides.before, &links.before, before), (sides.after, after))
            || is_elsewhere((sides.after, &links.after, after), (sides.before, before))
        {
            self.hush_all(&grown.pieces);
            self.tables.push((grown.pages, grown.tables));
        }
    }

    fn hush_all(&mut self, items: &Sides<Vec<usize>>) {
        for item in &items.before {
            (self.quiet.before[*item], self.changed.before[*item]) = (true, false);
        }
        for item in &items.after {
            (self.quiet.after[*item], self.changed.after[*item]) = (true, false);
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
}

/// Whether a word of a table here stands outside the same table there.
fn is_elsewhere(
    (here, links, (page, table)): (&Side<'_>, &[Option<Link>], (usize, &Rect)),
    (there, (other_page, other)): (&Side<'_>, (usize, &Rect)),
) -> bool {
    here.on(page)
        .filter(|i| here.items[*i].is_word() && table.contains(&here.items[*i].area, 1.0))
        .filter_map(|i| links[i].map(|link| &there.items[link.item]))
        .any(|item| item.page != other_page || !other.contains(&item.area, 1.0))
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
    let stretch = Stretch { across: axis(|point| point.x)?, down: axis(|point| point.y)? };
    let way = Way([stretch.across, stretch.down]);
    let (old, new) = (&before.0.page(before.1).drawing, &after.0.page(after.1).drawing);
    let pairs = before.0.elements(before.1).into_iter().zip(after.0.elements(after.1));
    pairs.into_iter().all(|(a, b)| dress::goes_along((old, a), (new, b), way)).then_some(stretch)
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
        if !look::same_style(a, b) {
            return None;
        }
        points.extend(dress::points(x, y)?);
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
