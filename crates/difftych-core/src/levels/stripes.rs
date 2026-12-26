//! The grounds of table rows go with their rows, like the borders do.
//!
//! In a striped table every second row has a ground. A new row gives all rows below it the other
//! ground, and nobody changed these rows: such grounds get no mark, but the pages a note. A ground
//! that got larger with changed words in its table gets no mark either. A ground that differs in any
//! other way stays changed.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use difftych_model::{Paint, Rect};

use super::borders::{Borders, is_as_long, link_pieces};
use super::items::Side;
use super::links::{Link, Links};
use super::rules::{Rules, paint};
use crate::result::Sides;

/// The grounds of one table end at the same places within so much, in pt.
const SAME: f32 = 0.5;
/// So far apart are the grounds of one table at most, by their height.
const FAR: f32 = 4.0;
/// The space for one row between two grounds, by their height. Rows may differ in height.
const ROW: [f32; 2] = [0.5, 1.6];
/// The middle of the row above or below a table with grounds is so near, by the height of a ground.
const REACH: f32 = 1.3;
/// So far above the first ground a new row may stand that made the stripes alternate.
const HEAD: f32 = 4.0;
/// Words whose baselines differ by no more stand in one line, in em.
const LINE: f32 = 0.2;
/// A wider gap divides the cells of a line, in em.
const CELL: f32 = 1.0;

/// What is known of the grounds beside their partners.
#[derive(Default)]
pub struct Stripes {
    /// Those that differ, but only because of a change elsewhere in their table.
    pub quiet: Sides<HashSet<usize>>,
    /// The tables with such grounds that got larger or smaller: their pages, and the boxes around them.
    pub grown: Vec<((usize, usize), Sides<Rect>)>,
    /// Pages with a table whose rows got the other ground.
    pub alternate: BTreeSet<(usize, usize)>,
    /// The pieces of all grounds that are drawn cell by cell.
    pub cells: Sides<HashSet<usize>>,
}

/// The grounds of a table, from top to bottom.
struct Table<'a> {
    page: usize,
    area: Rect,
    /// The box around the grounds and the rows directly above and below them.
    reach: Rect,
    bands: Vec<usize>,
    /// The colours that every second row has.
    stripes: Vec<&'a Paint>,
    /// Whether one of these colours occurs at least twice.
    is_striped: bool,
}

/// One document with its tables.
struct Half<'l, 's, 'a> {
    side: &'s Side<'a>,
    rules: &'l Rules,
    links: &'l [Option<Link>],
    tables: Vec<Table<'a>>,
    table_of: HashMap<usize, usize>,
    /// The grounds behind each word.
    behind: HashMap<usize, Vec<usize>>,
}

/// What becomes of a ground.
enum Fate {
    /// It stands behind the same words in the other document.
    Same(usize),
    /// Its row has the other ground there: the page of that row.
    Alternates(usize),
    /// Its row is new or gone.
    Own,
    Open,
}

/// Settles the grounds of rows, whatever partners they have so far.
pub fn settle(links: &mut Links<'_, '_>, rules: &Sides<Rules>, borders: &mut Borders) -> Stripes {
    let mut stripes = Stripes::default();
    let (before, after) = (links.before.clone(), links.after.clone());
    let old = Half::new(links.sides.before, &rules.before, &before);
    let new = Half::new(links.sides.after, &rules.after, &after);
    if old.tables.is_empty() && new.tables.is_empty() {
        return stripes;
    }
    stripes.cells = Sides { before: old.cells(), after: new.cells() };
    let mut taken = HashSet::new();
    for band in old.bands() {
        let pieces = &rules.before.all[band].pieces;
        match old.fate(band, &new) {
            Fate::Same(other) if taken.insert(other) => {
                if is_as_long(&rules.before.all[band], &rules.after.all[other]) {
                    if old.table(band).is_striped && new.table(other).is_striped {
                        link_pieces(links, &rules.before.all[band], &rules.after.all[other]);
                    }
                } else if let Some(grown) = grown((&old, band), (&new, other)) {
                    let there = &rules.after.all[other].pieces;
                    pieces.iter().for_each(|piece| links.part_before(*piece));
                    there.iter().for_each(|piece| links.part_after(*piece));
                    stripes.quiet.before.extend(pieces);
                    stripes.quiet.after.extend(there);
                    stripes.grown.push(grown);
                }
            }
            Fate::Alternates(page) => {
                pieces.iter().for_each(|piece| links.part_before(*piece));
                stripes.quiet.before.extend(pieces);
                stripes.alternate.insert((old.table(band).page, page));
            }
            Fate::Own => {
                pieces.iter().for_each(|piece| links.part_before(*piece));
                borders.own.before.extend(pieces);
            }
            _ => {}
        }
    }
    for band in new.bands() {
        let pieces = &rules.after.all[band].pieces;
        match new.fate(band, &old) {
            Fate::Alternates(page) => {
                pieces.iter().for_each(|piece| links.part_after(*piece));
                stripes.quiet.after.extend(pieces);
                stripes.alternate.insert((page, new.table(band).page));
            }
            Fate::Own => {
                pieces.iter().for_each(|piece| links.part_after(*piece));
                borders.own.after.extend(pieces);
            }
            _ => {}
        }
    }
    borders.own.before.extend(&stripes.quiet.before);
    borders.own.after.extend(&stripes.quiet.after);
    stripes
}

/// The table of a ground that got larger or smaller, if words changed in it.
fn grown(
    (old, a): (&Half<'_, '_, '_>, usize),
    (new, b): (&Half<'_, '_, '_>, usize),
) -> Option<((usize, usize), Sides<Rect>)> {
    let (before, after) = (old.table(a), new.table(b));
    // Several grounds, or one that is drawn cell by cell.
    let cells = old.rules.all[a].pieces.len().min(new.rules.all[b].pieces.len());
    let is_table = before.bands.len() > 1 || after.bands.len() > 1 || cells > 1;
    (is_table && (old.holds_change(before) || new.holds_change(after)))
        .then_some(((before.page, after.page), Sides { before: before.area, after: after.area }))
}

impl<'l, 's, 'a> Half<'l, 's, 'a> {
    fn new(side: &'s Side<'a>, rules: &'l Rules, links: &'l [Option<Link>]) -> Self {
        let mut half =
            Self { side, rules, links, tables: Vec::new(), table_of: HashMap::new(), behind: HashMap::new() };
        for (page, range) in &rules.of_page {
            half.add_tables(*page, range.clone().filter(|rule| rules.all[*rule].is_band).collect());
        }
        for (n, table) in half.tables.iter().enumerate() {
            half.table_of.extend(table.bands.iter().map(|band| (*band, n)));
        }
        for band in half.table_of.keys().copied().collect::<BTreeSet<_>>() {
            for word in &rules.all[band].row {
                half.behind.entry(*word).or_default().push(band);
            }
        }
        half
    }

    fn add_tables(&mut self, page: usize, mut bands: Vec<usize>) {
        let area = |band: usize| self.rules.all[band].area;
        bands.sort_by(|a, b| area(*a).top.total_cmp(&area(*b).top).then(a.cmp(b)));
        let first = self.tables.len();
        for band in bands {
            let one = area(band);
            let goes_on = |table: &&mut Table<'_>| {
                let space = one.top - table.area.bottom;
                same_ends(&one, &table.area) && (-SAME..=FAR * one.height()).contains(&space)
            };
            if let Some(table) = self.tables[first..].iter_mut().rev().find(goes_on) {
                table.area = table.area.union(&one);
                table.bands.push(band);
            } else {
                let table = Table {
                    page,
                    area: one,
                    reach: one,
                    bands: vec![band],
                    stripes: vec![],
                    is_striped: false,
                };
                self.tables.push(table);
            }
        }
        for n in first..self.tables.len() {
            let table = &self.tables[n];
            let [top, bottom] =
                [table.bands[0], table.bands[table.bands.len() - 1]].map(|band| REACH * area(band).height());
            let reach = Rect { top: table.area.top - top, bottom: table.area.bottom + bottom, ..table.area };
            let (stripes, is_striped) = self.stripes(page, &table.bands);
            let table = &mut self.tables[n];
            (table.reach, table.stripes, table.is_striped) = (reach, stripes, is_striped);
        }
    }

    /// The colours that every second one of these grounds has, and whether one of them comes again. The
    /// first ground may be that of a head, in any colour.
    fn stripes(&self, page: usize, bands: &[usize]) -> (Vec<&'a Paint>, bool) {
        let side: &'s Side<'a> = self.side;
        let color = |band: &usize| paint(side, self.rules.all[*band].pieces[0]);
        let mut found: Vec<&'a Paint> = Vec::new();
        let mut comes_again = false;
        for body in [bands, &bands[1..]] {
            let mut by_color: Vec<(&'a Paint, Vec<usize>)> = Vec::new();
            for band in body {
                let Some(paint) = color(band) else { continue };
                match by_color.iter_mut().find(|(other, _)| *other == paint) {
                    Some((_, same)) => same.push(*band),
                    None => by_color.push((paint, vec![*band])),
                }
            }
            // Two colours in turn, without a space between them.
            let in_turn = by_color.len() == 2
                && body.windows(2).all(|two| color(&two[0]) != color(&two[1]) && self.space(two) <= SAME);
            for (paint, same) in by_color {
                let again = same.len() > 1 && same.windows(2).all(|two| self.is_one_row(page, two));
                comes_again |= again;
                if (again || in_turn) && !found.contains(&paint) {
                    found.push(paint);
                }
            }
        }
        (found, comes_again)
    }

    fn space(&self, two: &[usize]) -> f32 {
        self.rules.all[two[1]].area.top - self.rules.all[two[0]].area.bottom
    }

    /// Whether there is room for exactly one row between two grounds.
    fn is_one_row(&self, page: usize, two: &[usize]) -> bool {
        let [a, b] = [two[0], two[1]].map(|band| self.rules.all[band].area);
        let (space, high) = (b.top - a.bottom, a.height().max(b.height()));
        if space < ROW[0] * a.height().min(b.height()) {
            return false;
        }
        let between = Rect { left: a.left, top: a.bottom, right: a.right, bottom: b.top };
        space <= ROW[1] * high
            || self.rules.of_page[&page].clone().map(|rule| &self.rules.all[rule]).any(|rule| {
                rule.is_band && rule.area.contains(&between, SAME) && between.contains(&rule.area, SAME)
            })
            || self.is_broken_row(page, &between)
    }

    /// Whether the lines between two grounds are one row with a cell of several lines: only one of them
    /// has words in all cells.
    fn is_broken_row(&self, page: usize, between: &Rect) -> bool {
        let cells = |line: &[usize]| {
            let mut areas: Vec<Rect> = line.iter().map(|word| self.side.items[*word].area).collect();
            areas.sort_by(|a, b| a.left.total_cmp(&b.left));
            let wide = CELL * line.first().map_or(0.0, |word| self.size(*word));
            1 + areas.windows(2).filter(|two| two[1].left - two[0].right > wide).count()
        };
        let cells: Vec<usize> =
            self.lines(self.words(page, between)).iter().map(|line| cells(line)).collect();
        let most = cells.iter().max();
        cells.iter().filter(|cells| Some(*cells) == most).count() == 1
    }

    /// Words by lines, from top to bottom.
    fn lines(&self, mut words: Vec<usize>) -> Vec<Vec<usize>> {
        let down = |word: &usize| self.side.items[*word].at.y;
        words.sort_by(|a, b| down(a).total_cmp(&down(b)).then(a.cmp(b)));
        words.chunk_by(|a, b| down(b) - down(a) <= LINE * self.size(*a)).map(<[usize]>::to_vec).collect()
    }

    fn size(&self, word: usize) -> f32 {
        self.side.word(word).map_or(0.0, |word| word.size)
    }

    /// The words of a page whose middle lies in a box.
    fn words(&self, page: usize, area: &Rect) -> Vec<usize> {
        self.side.on(page).filter(|i| self.side.items[*i].is_word() && self.is_in(*i, area)).collect()
    }

    fn is_in(&self, word: usize, area: &Rect) -> bool {
        let middle = self.side.items[word].area.middle();
        (area.left..=area.right).contains(&middle.x) && (area.top..=area.bottom).contains(&middle.y)
    }

    fn bands(&self) -> impl Iterator<Item = usize> {
        self.tables.iter().flat_map(|table| table.bands.iter().copied())
    }

    fn cells(&self) -> HashSet<usize> {
        let pieces = self.bands().map(|band| &self.rules.all[band].pieces);
        pieces.filter(|pieces| pieces.len() > 1).flatten().copied().collect()
    }

    fn table(&self, band: usize) -> &Table<'a> {
        &self.tables[self.table_of[&band]]
    }

    fn holds_change(&self, table: &Table<'_>) -> bool {
        self.words(table.page, &table.reach)
            .into_iter()
            .any(|word| self.links[word].is_none_or(|link| !link.same))
    }

    /// What becomes of a ground here in the `other` document.
    fn fate(&self, band: usize, other: &Half<'_, '_, '_>) -> Fate {
        let row = &self.rules.all[band].row;
        let table = self.table(band);
        let color = paint(self.side, self.rules.all[band].pieces[0]);
        let is_stripe = color.is_some_and(|color| table.stripes.contains(&color));
        let mut partners: Vec<usize> =
            row.iter().filter_map(|word| self.links[*word]).map(|link| link.item).collect();
        let long = |word: &usize| other.side.items[*word].area.width();
        // The longest word leads: in a numbered table the numbers may stay while the rows go on.
        partners.sort_by(|a, b| long(b).total_cmp(&long(a)).then(a.cmp(b)));
        let Some(first) = partners.first() else {
            return if row.is_empty() || !is_stripe { Fate::Open } else { Fate::Own };
        };
        let mut there: BTreeMap<usize, f32> = BTreeMap::new();
        for word in &partners {
            for band in other.behind.get(word).into_iter().flatten() {
                if paint(other.side, other.rules.all[*band].pieces[0]) == color {
                    *there.entry(*band).or_default() += long(word);
                }
            }
        }
        let all: f32 = partners.iter().map(long).sum();
        let most = there.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        // A ground behind the smaller part only counts when the stripes do not alternate.
        let rest = most.map_or(Fate::Open, |(band, _)| Fate::Same(band));
        if most.is_some_and(|(_, part)| 2.0 * part >= all) {
            return rest;
        }
        let Some(color) = color else { return rest };
        let page = other.side.items[*first].page;
        let is_like = |there: &&Table<'_>| {
            there.page == page
                && other.is_in(*first, &other.head(there))
                && (table.is_striped || there.is_striped)
                && self.is_stripe(table, color, other, there)
                && other.is_stripe(there, color, self, table)
        };
        let Some(there) = other.tables.iter().find(is_like) else { return rest };
        // Whether a row above came, went or changed its place.
        let (top, other_top) = (self.rules.all[band].area.top, other.side.items[*first].area.top);
        let above = Rect { bottom: top, ..self.head(table) };
        let other_above = Rect { bottom: other_top, ..other.head(there) };
        let differs = self.is_other(table.page, &above, other, (page, other_top))
            || other.is_other(page, &other_above, self, (table.page, top));
        if differs { Fate::Alternates(page) } else { rest }
    }

    /// Whether a colour is that of every second row, also in a table that only has room for one such row
    /// while the table `there` has more of them.
    fn is_stripe(
        &self,
        table: &Table<'_>,
        color: &Paint,
        other: &Half<'_, '_, '_>,
        there: &Table<'_>,
    ) -> bool {
        if table.stripes.contains(&color) {
            return true;
        }
        let of_color = |band: &&usize| paint(self.side, self.rules.all[**band].pieces[0]) == Some(color);
        let mut bands = table.bands.iter().filter(of_color);
        let (Some(band), None) = (bands.next(), bands.next()) else { return false };
        let area = self.rules.all[*band].area;
        let partners = other.words(there.page, &there.reach).into_iter().filter_map(|word| other.links[word]);
        let words = partners.map(|link| link.item).filter(|word| self.side.items[*word].page == table.page);
        let (above, below): (Vec<usize>, Vec<usize>) = words
            .filter(|word| !self.is_in(*word, &area))
            .partition(|word| self.side.items[*word].area.middle().y < area.top);
        there.stripes.contains(&color) && [above, below].into_iter().all(|words| self.lines(words).len() <= 1)
    }

    /// The box of a table with some rows above its first ground.
    fn head(&self, table: &Table<'_>) -> Rect {
        let first = self.rules.all[table.bands[0]].area;
        Rect { top: first.top - HEAD * first.height(), ..table.reach }
    }

    /// Whether a line of an area does not stand above a height on a page of the `other` document: at
    /// least half of its words. Cells that all rows have may meet those of another row.
    fn is_other(
        &self,
        page: usize,
        area: &Rect,
        other: &Half<'_, '_, '_>,
        (there, top): (usize, f32),
    ) -> bool {
        let stays = |word: &&usize| {
            self.links[**word].is_some_and(|link| {
                let partner = &other.side.items[link.item];
                partner.page == there && partner.area.middle().y < top
            })
        };
        self.lines(self.words(page, area))
            .iter()
            .any(|line| 2 * line.iter().filter(stays).count() <= line.len())
    }
}

fn same_ends(a: &Rect, b: &Rect) -> bool {
    (a.left - b.left).abs() <= SAME && (a.right - b.right).abs() <= SAME
}
