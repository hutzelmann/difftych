//! Which items count as changed beyond those without a partner, and which differences of a drawing
//! only follow from others and get no mark.

use std::collections::{BTreeSet, HashSet};

use difftych_model::{Content, Element, Mode, Point, Rect, Segment};

use super::bars::Bars;
use super::borders::{Borders, Grown};
use super::counted::Counted;
use super::dress::{self, Way};
use super::highlights;
use super::items::Side;
use super::links::{Link, Links, alike, far};
use super::order;
use super::stripes::Stripes;
use super::tints::{self, Lit};
use super::underlines::Underlines;
use super::{INSIDE, THIN, UNSEEN};
use crate::look;
use crate::result::Sides;

/// The edges of a frame that grew move alike up to so much, in pt.
const NEAR: f32 = 0.15;
/// Pages with more pairs of a removed and a new drawing are not searched for frames that grew.
const MOST: usize = 250_000;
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

    /// Whether nobody sees that it moved.
    fn is_still(&self) -> bool {
        self.across.iter().chain(&self.down).all(|by| by.abs() <= UNSEEN)
    }

    /// Whether nobody sees that it got higher or lower.
    fn is_as_high(&self) -> bool {
        (self.down[1] - self.down[0]).abs() <= UNSEEN
    }
}

/// Borders of a table that got longer or shorter without a known reason.
struct Waiting<'g> {
    grown: &'g Grown,
    pieces: Sides<Vec<usize>>,
    /// Whether the table has its note, since its other borders have a reason.
    is_told: bool,
}

pub struct Marks {
    pub changed: Sides<Vec<bool>>,
    /// Words that did not change but for a tint behind a part of them, with the letters that stand there.
    pub lit: Sides<Lit>,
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
    /// Needs all partners as they stay, so it comes after [`join_resized`]. The order of the steps matters:
    /// a drawing that is quiet is no reason for a later step to mark something else.
    pub fn new(
        links: &Links<'_, '_>,
        borders: &Borders,
        (stripes, lines): (Stripes, Underlines),
        counted: &Counted,
        pairs: &[(usize, usize)],
    ) -> Self {
        // Of the partners: whatever has none that looks the same counts as changed until a step says why
        // it differs.
        let changed =
            |links: &[Option<Link>]| links.iter().map(|link| link.is_none_or(|link| !link.same)).collect();
        let mut marks = Self {
            changed: Sides { before: changed(links.before()), after: changed(links.after()) },
            lit: Sides::default(),
            quiet: Sides {
                before: vec![false; links.before().len()],
                after: vec![false; links.after().len()],
            },
            grown: Vec::new(),
            lines: lines.grown,
            tables: Vec::new(),
            alternate: stripes.alternate,
            cells: stripes.cells,
        };
        // Of the marks so far: the words without a partner that looks the same. They are the reason why the
        // lines of a table grew. Lines without such a reason wait for the last step and are quiet till then.
        let waiting: Vec<Waiting<'_>> =
            borders.grown.iter().filter_map(|grown| marks.table(links, grown, pairs)).collect();
        // Of `borders`, `stripes` and `underlines`: what they found to differ only because of something else.
        // The steps below must know it, or they take such lines and grounds for frames or bars.
        marks.tables.extend(stripes.grown);
        marks.hush_all(&borders.continued);
        for item in stripes.quiet.before.into_iter().chain(lines.quiet.before) {
            (marks.quiet.before[item], marks.changed.before[item]) = (true, false);
        }
        for item in stripes.quiet.after.into_iter().chain(lines.quiet.after) {
            (marks.quiet.after[item], marks.changed.after[item]) = (true, false);
        }
        for pair in pairs {
            // Of the steps above: which drawings are still open, and the changed words, since a frame grew
            // with these.
            marks.stretched(links, borders, counted, *pair);
            // Of `stretched` only that it is done with these pages: a word that merely came to lie on top
            // is no reason why its frame grew.
            for (before, after) in order::turned(links, *pair, &lines.at_ends) {
                (marks.changed.before[before], marks.changed.after[after]) = (true, true);
            }
        }
        // Of all steps above: the lines and bars that are still changed, since the words at them get a mark.
        // Those of tables and those that grew are quiet by now.
        let whole = highlights::mark(links, &mut marks.changed, &marks.quiet);
        // Of `order` and `highlights`: the last changed words, any of which may be the reason that the
        // waiting lines lack.
        waiting.into_iter().for_each(|waiting| marks.release(links, waiting));
        // Of all steps: the grounds that are still changed. Words on them are no reason for a table to grow, so
        // nothing comes after this.
        marks.lit = tints::mark(links, &mut marks.changed, (&whole, &marks.quiet), pairs);
        marks
    }

    /// Finds frames and lines that grew with changed words or with numbers that counted on, then the
    /// connectors that lead to them or to something else that moved.
    fn stretched(
        &mut self,
        links: &Links<'_, '_>,
        borders: &Borders,
        counted: &Counted,
        (i, j): (usize, usize),
    ) {
        let (before, after) = (links.sides.before, links.sides.after);
        let fits = fits(links, borders, (i, j));
        if fits.is_empty() {
            return;
        }
        let mut moved: Vec<(Rect, Stretch)> = Vec::new();
        let bars = Bars::new(links, (i, j));
        for (a, b, stretch) in &fits {
            let changed = [&self.changed.before[..], &self.changed.after[..]];
            let grew = || {
                bars.grew(links, (*a, *b), changed)
                    || bars.spanned((*a, *b)).any(|words| counted.explain(links, (*a, *b), words))
            };
            if self.is_open(*a, *b) && stretch.is_level() && grew() {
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
                    || self.holds_change(after, j, &self.changed.after, new)
                    || stretch.is_as_high() && counted.explain_box(links, (*a, *b)));
            if grew {
                self.hush(*a, *b);
                self.grown.push((*a, *b));
                moved.push((*old, *stretch));
            }
        }
        for item in before.on(i) {
            if let Some(link) = links.before()[item].filter(|link| after.items[link.item].page == j) {
                let [x, y] = link.by;
                moved.push((before.items[item].area, Stretch { across: [x, x], down: [y, y] }));
            }
        }
        for (a, b, _) in &fits {
            // A line under a number leads to nothing either, though its end moved with the word behind it.
            let is_at_number = || bars.spanned((*a, *b)).any(|(old, new)| counted.is_in(old, new));
            if self.is_open(*a, *b)
                && !bars.divide((*a, *b))
                && !is_at_number()
                && leads(&ends((before, *a), (after, *b)), &moved)
            {
                self.hush(*a, *b);
            }
        }
    }

    /// The borders of a table that grew with changed words, or with rows that came or went, get no mark,
    /// but the table gets a note. Gives the borders for which no reason is known so far; until all changed
    /// words are known they say nothing about other things.
    fn table<'g>(
        &mut self,
        links: &Links<'_, '_>,
        grown: &'g Grown,
        pairs: &[(usize, usize)],
    ) -> Option<Waiting<'g>> {
        // A row that went to a table on another page got the width of that one.
        if self.has_changed_word(links, grown) || !pairs.contains(&grown.pages) {
            self.hush_all(&grown.pieces);
            self.tables.push((grown.pages, grown.tables));
            return None;
        }
        let (old, new) = (&grown.tables.before, &grown.tables.after);
        // The line below a head may still be one below words.
        if old.height().min(new.height()) <= THIN {
            return None;
        }
        let sides = links.sides;
        let (before, after) = ((grown.pages.0, old), (grown.pages.1, new));
        // Rows that left make the upright lines shorter, others that came make them longer.
        let has_reason = if new.height() < old.height() {
            is_elsewhere((sides.before, links.before(), before), (sides.after, after))
        } else {
            is_elsewhere((sides.after, links.after(), after), (sides.before, before))
        };
        let is_open = |side: &Side<'_>, item: &usize| {
            let area = &side.items[*item].area;
            !has_reason || area.width() > area.height()
        };
        let open = |side: &Side<'_>, pieces: &[usize]| -> Vec<usize> {
            pieces.iter().copied().filter(|item| is_open(side, item)).collect()
        };
        let mut pieces = Sides {
            before: open(sides.before, &grown.pieces.before),
            after: open(sides.after, &grown.pieces.after),
        };
        let is_told = has_reason && pieces.before.len() < grown.pieces.before.len();
        if is_told {
            let with_reason = |all: &[usize], open: &[usize]| -> Vec<usize> {
                all.iter().copied().filter(|item| !open.contains(item)).collect()
            };
            self.hush_all(&Sides {
                before: with_reason(&grown.pieces.before, &pieces.before),
                after: with_reason(&grown.pieces.after, &pieces.after),
            });
            self.tables.push((grown.pages, grown.tables));
        }
        // Pieces that stayed as they were have their partners and wait for nothing.
        pieces.before.retain(|item| self.changed.before[*item]);
        pieces.after.retain(|item| self.changed.after[*item]);
        self.hush_all(&pieces);
        Some(Waiting { grown, pieces, is_told })
    }

    /// Now all changed words are known, also those that got a bar.
    fn release(&mut self, links: &Links<'_, '_>, waiting: Waiting<'_>) {
        if self.has_changed_word(links, waiting.grown) {
            if !waiting.is_told {
                self.tables.push((waiting.grown.pages, waiting.grown.tables));
            }
            self.hush_all(&waiting.grown.pieces);
            return;
        }
        for item in waiting.pieces.before {
            (self.quiet.before[item], self.changed.before[item]) = (false, true);
        }
        for item in waiting.pieces.after {
            (self.quiet.after[item], self.changed.after[item]) = (false, true);
        }
    }

    fn has_changed_word(&self, links: &Links<'_, '_>, grown: &Grown) -> bool {
        let holds = |side: &Side<'_>, changed: &[bool], parts: &[(usize, Rect)]| {
            parts.iter().any(|(page, area)| self.holds_change(side, *page, changed, area))
        };
        let (sides, sure) = (links.sides, grown.sure);
        let count = |parts: &[(usize, Rect)]| if has_moved_row(links, grown) { parts.len() } else { sure };
        let [old, new] = [&grown.parts.before, &grown.parts.after];
        holds(sides.before, &self.changed.before, &old[..count(old).min(old.len())])
            || holds(sides.after, &self.changed.after, &new[..count(new).min(new.len())])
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
            .any(|i| side.items[i].is_word() && changed[i] && area.contains(&side.items[i].area, INSIDE))
    }
}

/// Whether a row of a table that grew went to another place or came from there.
fn has_moved_row(links: &Links<'_, '_>, grown: &Grown) -> bool {
    let sides = links.sides;
    let before = (grown.pages.0, &grown.tables.before);
    let after = (grown.pages.1, &grown.tables.after);
    is_elsewhere((sides.before, links.before(), before), (sides.after, after))
        || is_elsewhere((sides.after, links.after(), after), (sides.before, before))
}

/// Whether a word of a table here stands outside the same table there.
fn is_elsewhere(
    (here, links, (page, table)): (&Side<'_>, &[Option<Link>], (usize, &Rect)),
    (there, (other_page, other)): (&Side<'_>, (usize, &Rect)),
) -> bool {
    here.on(page)
        .filter(|i| here.items[*i].is_word() && table.contains(&here.items[*i].area, INSIDE))
        .filter_map(|i| links[i].map(|link| &there.items[link.item]))
        .any(|item| item.page != other_page || !other.contains(&item.area, INSIDE))
}

/// Joins drawings that only became a little larger or smaller. A box behind a number goes with it: one that found
/// another box is free after this if its own one got another width.
pub fn join_resized(
    links: &mut Links<'_, '_>,
    borders: &Borders,
    counted: &Counted,
    pairs: &[(usize, usize)],
) {
    let (before, after) = (links.sides.before, links.sides.after);
    let mut grounds = counted.grounds(links);
    grounds.retain(|(a, b)| stretch((before, *a), (after, *b)).is_some_and(|stretch| stretch.is_as_high()));
    for (a, b) in &grounds {
        if links.before()[*a].is_none_or(|link| link.item != *b) {
            links.part_before(*a);
            links.part_after(*b);
        }
    }
    let grounds: BTreeSet<(usize, usize)> = grounds.into_iter().collect();
    let old: HashSet<usize> = grounds.iter().map(|pair| pair.0).collect();
    let new: HashSet<usize> = grounds.iter().map(|pair| pair.1).collect();
    for pair in pairs {
        for (a, b, stretch) in fits(links, borders, *pair) {
            let is_apart = (old.contains(&a) || new.contains(&b)) && !grounds.contains(&(a, b));
            let is_near = stretch.growth() <= UNSEEN && links.is_free(a, b) && !is_apart;
            if is_near && (stretch.is_still() || !hold_others(links, (a, b))) {
                links.join_alike(a, b);
            }
        }
    }
}

/// Whether the words in two boxes went elsewhere or came from there: then these are two boxes that are about as large
/// by chance.
fn hold_others(links: &Links<'_, '_>, (before, after): (usize, usize)) -> bool {
    let words = |side: &Side<'_>, item: usize| -> Vec<usize> {
        let area = side.items[item].area;
        let is_in = |i: &usize| side.items[*i].is_word() && side.items[*i].is_in(&area);
        side.on(side.items[item].page).filter(is_in).collect()
    };
    let (old, new) = (words(links.sides.before, before), words(links.sides.after, after));
    let mut partners = old.iter().filter_map(|word| links.before()[*word]).peekable();
    partners.peek().is_some()
        && new.iter().any(|word| links.after()[*word].is_some())
        && !partners.any(|link| new.contains(&link.item))
}

/// Drawings without a partner that can be the same one in another size, those that moved least first.
fn fits(links: &Links<'_, '_>, borders: &Borders, (i, j): (usize, usize)) -> Vec<(usize, usize, Stretch)> {
    let (before, after) = (links.sides.before, links.sides.after);
    let free = |side: &Side<'_>, page: usize, found: &[Option<Link>], own: &HashSet<usize>| -> Vec<usize> {
        let is_free = |i: &usize| found[*i].is_none() && !side.items[*i].is_word() && !own.contains(i);
        side.on(page).filter(is_free).collect()
    };
    let old = free(before, i, links.before(), &borders.own.before);
    let new = free(after, j, links.after(), &borders.own.after);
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

/// The two ends of an open line with their ways. A frame of four lines has none, though each of them is open.
fn ends(before: (&Side<'_>, usize), after: (&Side<'_>, usize)) -> Vec<(Point, [f32; 2])> {
    let open = match before.0.elements(before.1)[..] {
        [Element { content: Content::Path { shape, mode: Mode::Stroke(_) }, .. }] => {
            !shape.0.contains(&Segment::Close)
        }
        _ => false,
    };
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
