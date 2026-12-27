//! The borders of tables go with the rows and columns they belong to.
//!
//! All borders of a table look alike, so what stands near a line does not tell which one it is when
//! a row was added: its words do. A line belongs to the row above it, and an upright one to the
//! column to its left. A new row brings its own borders.
//!
//! A line may be drawn in pieces, one for each column. The reader sees one line, which stays the
//! same when only the joints move. The ground of a row is drawn in the same way.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use difftych_model::Rect;

use super::UNSEEN;
use super::heads;
use super::items::{Item, Side};
use super::links::{Links, alike};
use super::parts;
use super::rules::{Rule, Rules, paint};
use crate::result::Sides;

/// What the words above or to the left count, those below or to the right, and all others in the row.
const COUNTS: [f32; 3] = [1.0, 0.8, 0.1];
/// The same for the first line of a table or a row, when no words stand before it: it stays the first.
const FIRST: f32 = 1.0;
/// The same for how thick it is.
const THICK: f32 = 0.1;
/// Pieces whose edges are no further apart lie on each other, in pt.
const STACKED: f32 = 0.06;

/// The borders of one table that grew.
pub struct Grown {
    pub pages: (usize, usize),
    pub pieces: Sides<Vec<usize>>,
    /// The boxes around the table, or only its line if it has a single one.
    pub tables: Sides<Rect>,
    /// Where changed words tell why it grew: its pages and boxes, those of this page first.
    pub parts: Sides<Vec<(usize, Rect)>>,
    /// So many of these parts count on each side if no row went elsewhere.
    pub sure: usize,
}

/// What is known of the borders beside their partners.
#[derive(Default)]
pub struct Borders {
    /// Those that belong to a row or column without a partner. Another line that looks like one of
    /// them is still another line.
    pub own: Sides<HashSet<usize>>,
    pub grown: Vec<Grown>,
    /// Lines that are only there because a table goes over the end of a page on one side.
    pub continued: Sides<Vec<usize>>,
}

/// A line before and one after that stand at the same words.
struct Pair {
    before: usize,
    after: usize,
    support: f32,
    /// How far they are from having gone the way of these words.
    off: f32,
}

struct Tables<'k, 's, 'a> {
    links: &'k mut Links<'s, 'a>,
    before: &'k Rules,
    after: &'k Rules,
    /// How far each line went that has its partner.
    settled: Sides<BTreeMap<usize, [f32; 2]>>,
    /// The partners of these lines, also of those that grew.
    joined: Vec<(usize, usize)>,
    /// The place of each pair of tables among those that grew.
    grown: HashMap<(usize, usize), usize>,
    /// The lines behind the pieces after.
    rule_of: HashMap<usize, usize>,
}

/// Finds the partners of all lines that stand at words, whatever partners they have so far.
pub fn settle(links: &mut Links<'_, '_>, rules: &Sides<Rules>) -> Borders {
    let (before, after) = (&rules.before, &rules.after);
    if before.all.is_empty() || after.all.is_empty() {
        return Borders::default();
    }
    let of = |(n, rule): (usize, &Rule)| rule.pieces.iter().map(move |piece| (*piece, n)).collect::<Vec<_>>();
    let rule_of = after.all.iter().enumerate().flat_map(of).collect();
    let mut tables = Tables {
        links,
        before,
        after,
        settled: Sides::default(),
        joined: Vec::new(),
        grown: HashMap::new(),
        rule_of,
    };
    let mut borders = Borders::default();
    for pair in tables.pairs() {
        tables.join(&pair, &mut borders);
    }
    let old = tables.loosen();
    tables.go_along();
    tables.restore(old);
    tables.stay();
    tables.keep_place();
    tables.own(&mut borders);
    borders.continued = parts::continued(tables.links, rules, &tables.joined);
    borders
}

/// Which words stand where at a line.
fn places(rule: &Rule) -> [&Vec<usize>; 3] {
    [&rule.beside[0], &rule.beside[1], &rule.row]
}

impl Tables<'_, '_, '_> {
    /// Lines at the same words, those with the most support first.
    fn pairs(&self) -> Vec<Pair> {
        let mut at: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (n, rule) in self.after.all.iter().enumerate() {
            for (place, words) in places(rule).into_iter().enumerate() {
                words.iter().for_each(|word| at.entry((place, *word)).or_default().push(n));
            }
        }
        let mut pairs = Vec::new();
        for (before, rule) in self.before.all.iter().enumerate() {
            let mut found: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
            for (place, words) in places(rule).into_iter().enumerate() {
                for link in words.iter().filter_map(|word| self.links.before()[*word]) {
                    for after in at.get(&(place, link.item)).into_iter().flatten() {
                        let other = &self.after.all[*after];
                        let share = COUNTS[place] / words.len().max(places(other)[place].len()) as f32;
                        let way = way(rule, other);
                        let off = (way[0] - link.by[0]).abs() + (way[1] - link.by[1]).abs();
                        let (support, least) = found.entry(*after).or_insert((0.0, f32::MAX));
                        *support += share;
                        *least = least.min(off);
                    }
                }
            }
            for after in self.first_lines(&found, before, &at) {
                let entry = found.entry(after).or_insert((0.0, 0.0));
                entry.0 += FIRST;
            }
            let fits = found.into_iter().filter(|(after, _)| self.fits(before, *after));
            pairs.extend(fits.map(|(after, (support, off))| Pair { before, after, support, off }));
        }
        pairs.sort_by(|a, b| {
            let first = b.support.total_cmp(&a.support).then(a.off.total_cmp(&b.off));
            first.then((a.before, a.after).cmp(&(b.before, b.after)))
        });
        pairs
    }

    /// The line that is the first one of the same table, or of the same row if it is upright. `found` are
    /// the lines at the same words, and `at` tells which lines stand at each word.
    fn first_lines(
        &self,
        found: &BTreeMap<usize, (f32, f32)>,
        before: usize,
        at: &HashMap<(usize, usize), Vec<usize>>,
    ) -> Vec<usize> {
        if !self.before.is_first(before) {
            return Vec::new();
        }
        if !self.before.all[before].is_level {
            return found.keys().copied().filter(|after| self.after.is_first(*after)).collect();
        }
        // The lines of one table stand below the same words.
        let rules = self.before.table(before).rules.iter().map(|rule| &self.before.all[*rule]);
        let words = rules.filter(|rule| rule.is_level).flat_map(|rule| &rule.beside[0]);
        let partners = words.filter_map(|word| self.links.before()[*word]);
        let tables: BTreeSet<usize> = partners
            .filter_map(|link| at.get(&(0, link.item)))
            .flatten()
            .map(|rule| self.after.all[*rule].table)
            .collect();
        let rules = tables.iter().flat_map(|table| &self.after.tables[*table].rules);
        rules.copied().filter(|rule| self.after.all[*rule].is_level && self.after.is_first(*rule)).collect()
    }

    /// Whether two lines can be the same one, perhaps with another length. The ground of a row must be
    /// as large, and is only looked at when it is drawn in pieces.
    fn fits(&self, before: usize, after: usize) -> bool {
        let (a, b) = (&self.before.all[before], &self.after.all[after]);
        let thick = |rule: &Rule| rule.area.width().min(rule.area.height());
        let same_size = if a.is_band {
            is_as_long(a, b) && a.pieces.len().max(b.pieces.len()) > 1
        } else {
            (thick(a) - thick(b)).abs() <= THICK
        };
        a.is_level == b.is_level
            && a.is_band == b.is_band
            && same_size
            && paint(self.links.sides.before, a.pieces[0]) == paint(self.links.sides.after, b.pieces[0])
    }

    fn join(&mut self, pair: &Pair, borders: &mut Borders) {
        let (i, j) = (pair.before, pair.after);
        if self.settled.before.contains_key(&i) || self.settled.after.contains_key(&j) {
            return;
        }
        let (a, b) = (&self.before.all[i], &self.after.all[j]);
        if is_as_long(a, b) {
            self.link(i, j);
        } else if let Some(n) = self.grown_table(i, j, borders) {
            a.pieces.iter().for_each(|piece| self.links.part_before(*piece));
            b.pieces.iter().for_each(|piece| self.links.part_after(*piece));
            borders.grown[n].pieces.before.extend(&a.pieces);
            borders.grown[n].pieces.after.extend(&b.pieces);
            self.settle(i, j, way(a, b));
        }
    }

    /// The number of the table that two lines of other lengths belong to, if they belong to one.
    fn grown_table(&mut self, i: usize, j: usize, borders: &mut Borders) -> Option<usize> {
        let (a, b) = (&self.before.all[i], &self.after.all[j]);
        if let Some(known) = self.grown.get(&(a.table, b.table)) {
            return Some(*known);
        }
        let (tables, (parts, sure)) = if self.before.is_table(i) && self.after.is_table(j) {
            let tables = Sides { before: self.before.table(i).area, after: self.after.table(j).area };
            (tables, parts::parts((self.before, a.table), (self.after, b.table)))
        } else {
            let old = level_rows(self.links.sides.before, a)?;
            let new = level_rows(self.links.sides.after, b)?;
            let parts = Sides { before: vec![(a.page, old)], after: vec![(b.page, new)] };
            (Sides { before: a.area, after: b.area }, (parts, 1))
        };
        self.grown.insert((a.table, b.table), borders.grown.len());
        borders.grown.push(Grown { pages: (a.page, b.page), pieces: Sides::default(), tables, parts, sure });
        Some(borders.grown.len() - 1)
    }

    fn settle(&mut self, i: usize, j: usize, by: [f32; 2]) {
        self.settled.before.insert(i, by);
        self.settled.after.insert(j, by);
        self.joined.push((i, j));
    }

    fn link(&mut self, i: usize, j: usize) {
        let by = link_pieces(self.links, &self.before.all[i], &self.after.all[j]);
        self.settle(i, j, by);
    }

    /// Takes the partners of the other lines in tables that have settled ones, and gives them back.
    fn loosen(&mut self) -> Vec<(usize, usize)> {
        let known = |rules: &Rules, settled: &BTreeMap<usize, [f32; 2]>| -> HashSet<usize> {
            settled.keys().filter(|rule| rules.is_table(**rule)).map(|rule| rules.all[*rule].table).collect()
        };
        let tables = known(self.before, &self.settled.before);
        let mut old = Vec::new();
        for (i, rule) in self.before.all.iter().enumerate() {
            if self.settled.before.contains_key(&i) || !tables.contains(&rule.table) {
                continue;
            }
            for piece in &rule.pieces {
                let partner = self.links.before()[*piece].and_then(|link| self.rule_of.get(&link.item));
                old.extend(partner.map(|partner| (i, *partner)));
                self.links.part_before(*piece);
            }
        }
        let tables = known(self.after, &self.settled.after);
        for (j, rule) in self.after.all.iter().enumerate() {
            if !self.settled.after.contains_key(&j) && tables.contains(&rule.table) {
                rule.pieces.iter().for_each(|piece| self.links.part_after(*piece));
            }
        }
        old.dedup();
        old
    }

    /// Lets lines without words go the way of the nearest settled lines of their table, if a line
    /// that looks the same stands there.
    fn go_along(&mut self) {
        loop {
            let mut found = Vec::new();
            for (i, rule) in self.before.all.iter().enumerate() {
                if self.settled.before.contains_key(&i) || !self.before.is_table(i) {
                    continue;
                }
                let beside = self.before.table(i).rules.iter().filter(|other| self.before.touch(i, **other));
                let mut ways: Vec<(usize, [f32; 2])> = beside
                    .filter_map(|other| Some((self.page_after(*other)?, *self.settled.before.get(other)?)))
                    .collect();
                ways.sort_by(|a, b| {
                    a.0.cmp(&b.0).then(a.1[1].total_cmp(&b.1[1])).then(a.1[0].total_cmp(&b.1[0]))
                });
                ways.dedup();
                let partner = ways.iter().find_map(|(page, by)| {
                    self.after.of_page.get(page)?.clone().find(|j| {
                        let other = &self.after.all[*j];
                        !self.settled.after.contains_key(j)
                            && is_as_long(rule, other)
                            && alike(way(rule, other), *by, UNSEEN)
                            && self.fits(i, *j)
                    })
                });
                found.extend(partner.map(|j| (i, j)));
            }
            let mut joined = false;
            for (i, j) in found {
                if !self.settled.after.contains_key(&j) {
                    self.link(i, j);
                    joined = true;
                }
            }
            if !joined {
                break;
            }
        }
    }

    /// The page of the partner of a settled line.
    fn page_after(&self, before: usize) -> Option<usize> {
        let link = self.links.before()[self.before.all[before].pieces[0]]?;
        Some(self.links.sides.after.items[link.item].page)
    }

    /// Lines that meet no other one, as in tables without upright lines, get their old partners back.
    fn restore(&mut self, old: Vec<(usize, usize)>) {
        for (i, j) in old {
            let is_open = !self.settled.before.contains_key(&i) && !self.settled.after.contains_key(&j);
            let meets = |rules: &Rules, settled: &BTreeMap<usize, [f32; 2]>, one: usize| {
                let rules_beside = &rules.table(one).rules;
                rules_beside.iter().any(|other| settled.contains_key(other) && rules.touch(one, *other))
            };
            if is_open
                && is_as_long(&self.before.all[i], &self.after.all[j])
                && !meets(self.before, &self.settled.before, i)
                && !meets(self.after, &self.settled.after, j)
            {
                self.link(i, j);
            }
        }
    }

    /// When rows or columns change places, their lines did too, and nobody sees it if each stands where one
    /// that looks the same stood. Then all of them stay.
    fn stay(&mut self) {
        let after: HashMap<usize, usize> = self.joined.iter().copied().collect();
        let before: HashMap<usize, usize> = self.joined.iter().map(|(i, j)| (*j, *i)).collect();
        let mut seen: HashSet<usize> = HashSet::new();
        for (first, _) in self.joined.clone() {
            let mut ring: Vec<(usize, usize)> = Vec::new();
            let mut line = first;
            let is_closed = loop {
                if !seen.insert(line) {
                    break line == first && ring.len() > 1;
                }
                let Some(there) = self.at_its_place(line, after[&line], &before) else { break false };
                ring.push((line, there));
                line = before[&there];
            };
            if is_closed {
                for (i, j) in &ring {
                    link_pieces(self.links, &self.before.all[*i], &self.after.all[*j]);
                }
                let ring: HashMap<usize, usize> = ring.into_iter().collect();
                self.joined.iter_mut().for_each(|(i, j)| *j = ring.get(i).copied().unwrap_or(*j));
            }
        }
    }

    /// The line with a partner that stands where an earlier one stood and looks the same, on the page of
    /// that one's `partner`.
    fn at_its_place(&self, line: usize, partner: usize, known: &HashMap<usize, usize>) -> Option<usize> {
        let (old, page) = (&self.before.all[line], self.after.all[partner].page);
        self.after.of_page.get(&page)?.clone().find(|there| {
            let new = &self.after.all[*there];
            alike(way(old, new), [0.0; 2], UNSEEN)
                && is_as_long(old, new)
                && self.fits(line, *there)
                && known.get(there).is_some_and(|other| self.before.all[*other].page == old.page)
        })
    }

    /// Between rows that changed places a line may be left because the one below its row now has another
    /// colour. Nobody sees it if one that looks the same is left at its place. The rows above both must have
    /// partners: a new row brings its own line.
    fn keep_place(&mut self) {
        for i in 0..self.before.all.len() {
            let old = &self.before.all[i];
            if !old.is_level || old.is_band || self.links.before()[old.pieces[0]].is_some() {
                continue;
            }
            let Some(page) = self.known_row(&old.beside[0]) else { continue };
            let there = self.after.of_page.get(&page).cloned().into_iter().flatten().find(|j| {
                let new = &self.after.all[*j];
                self.links.after()[new.pieces[0]].is_none()
                    && alike(way(old, new), [0.0; 2], UNSEEN)
                    && is_as_long(old, new)
                    && self.fits(i, *j)
                    && new.beside[0].iter().all(|word| self.links.after()[*word].is_some())
            });
            if let Some(j) = there {
                self.link(i, j);
            }
        }
    }

    /// The page after of a row whose words all have partners on one page.
    fn known_row(&self, words: &[usize]) -> Option<usize> {
        let page = |word: &usize| Some(self.links.sides.after.items[self.links.before()[*word]?.item].page);
        let first = page(words.first()?)?;
        words.iter().all(|word| page(word) == Some(first)).then_some(first)
    }

    /// What is left in a table with settled lines belongs to rows and columns that are new or gone.
    fn own(&self, borders: &mut Borders) {
        let left = |rules: &Rules, settled: &BTreeMap<usize, [f32; 2]>| -> HashSet<usize> {
            let tables: HashSet<usize> = settled.keys().map(|rule| rules.all[*rule].table).collect();
            let is_left = |(n, rule): &(usize, &Rule)| {
                rules.is_table(*n) && tables.contains(&rule.table) && !settled.contains_key(n)
            };
            rules.all.iter().enumerate().filter(is_left).flat_map(|(_, rule)| rule.pieces.clone()).collect()
        };
        borders.own = Sides {
            before: left(self.before, &self.settled.before),
            after: left(self.after, &self.settled.after),
        };
    }
}

/// Joins the pieces of two lines, each with the one that covers most of it, and tells how far they went.
pub fn link_pieces(links: &mut Links<'_, '_>, a: &Rule, b: &Rule) -> [f32; 2] {
    let by = way(a, b);
    let (old, new) = (&links.sides.before.items, &links.sides.after.items);
    let common = |piece: usize, other: usize| {
        let (one, two) = (&old[piece].area, &new[other].area);
        if a.is_level {
            (one.right + by[0]).min(two.right) - (one.left + by[0]).max(two.left)
        } else {
            (one.bottom + by[1]).min(two.bottom) - (one.top + by[1]).max(two.top)
        }
    };
    let most = |a: &(f32, usize), b: &(f32, usize)| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1));
    let ahead: Vec<(usize, usize)> = a
        .pieces
        .iter()
        .filter_map(|one| {
            let (_, two) = b.pieces.iter().map(|two| (common(*one, *two), *two)).max_by(most)?;
            Some((*one, as_deep((old, &a.pieces, *one), (new, &b.pieces, two))))
        })
        .collect();
    let back: Vec<(usize, usize)> = b
        .pieces
        .iter()
        .filter_map(|two| {
            let (_, one) = a.pieces.iter().map(|one| (common(*one, *two), *one)).max_by(most)?;
            Some((as_deep((new, &b.pieces, *two), (old, &a.pieces, one)), *two))
        })
        .collect();
    links.join_parts(&ahead, &back, by);
    by
}

/// The rows of the table that a single line belongs to.
fn level_rows(side: &Side<'_>, line: &Rule) -> Option<Rect> {
    if line.is_level && !line.is_band { heads::rows_at(side, line.page, &line.area) } else { None }
}

/// Of the pieces that lie on each other at the place of `found` the one that is as deep in its pile as
/// `piece` in its own. A label that is painted twice hides the line between both, so the lower one must
/// not become the partner of the upper one.
fn as_deep(
    (here, pieces, piece): (&[Item], &[usize], usize),
    (there, others, found): (&[Item], &[usize], usize),
) -> usize {
    let pile = |items: &[Item], pieces: &[usize], one: usize| -> Vec<usize> {
        let area = items[one].area;
        let is_there = |other: &usize| {
            area.contains(&items[*other].area, STACKED) && items[*other].area.contains(&area, STACKED)
        };
        // Items are numbered in the order of painting.
        let mut pile: Vec<usize> = pieces.iter().copied().filter(is_there).collect();
        pile.sort_unstable();
        pile
    };
    let depth = pile(here, pieces, piece).iter().take_while(|other| **other != piece).count();
    pile(there, others, found).get(depth).copied().unwrap_or(found)
}

fn way(a: &Rule, b: &Rule) -> [f32; 2] {
    [b.area.left - a.area.left, b.area.top - a.area.top]
}

pub fn is_as_long(a: &Rule, b: &Rule) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= UNSEEN;
    near(a.area.width(), b.area.width()) && near(a.area.height(), b.area.height())
}
