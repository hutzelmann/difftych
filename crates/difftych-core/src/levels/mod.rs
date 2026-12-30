//! The levels of all that stands on pages that belong together.
//!
//! In the order of [`compare`]; each step builds on the partners that the ones before it found:
//!
//! 1. `frames`, `objects`, `items`: words and drawings, with equal numbers for equal contents,
//! 2. `runs`, `lines`, `twins`, `wording`: equal lines that follow each other in a text, then whole lines
//!    that stayed the same or nearly so, also over the end of a page, each in type of its own size, and which
//!    rows of one wording are two rows and share cells by chance only,
//! 3. `partners`, first part (`sure`): partners on pages that belong together, by what stands around each
//!    thing, as far as much speaks for them,
//! 4. `stays`: titles, logos and bars that stand where they stood, also on a second partner page,
//! 5. `travel`: partners on other pages, for text and figures that are free so far,
//! 6. `partners`, second part (`rest`): what found no partner on another page either and has less that
//!    speaks for it,
//! 7. `wraps`, `gaps`, `signs`, `leaders`: words that broke to the next line of a box close beside another
//!    one, single words between words that have a partner, formulas whose spaces stretched with their line,
//!    and lines with dots, whose title tells what dots and number belong to,
//! 8. `noise`: numbers that only counted on, by the rules `references`, `citations` and `page_numbers`
//!    and the `slots` they stand in, and by `list_numbers`,
//! 9. `rules`, `borders`, `heads`, `parts`: the lines of tables, by the rows and columns they belong to,
//!    also a single line below a head and the lines on the next page,
//! 10. `stripes`: the grounds of rows, which alternate when a row was added,
//! 11. `underlines`: lines under words that broke elsewhere, piece by piece with their words,
//! 12. `marks`, first part (`join_resized`): boxes that go with the number on them, and drawings that became
//!     larger or smaller by less than anybody sees. From here on nothing gets another partner,
//! 13. `marks`, second part (`Marks::new`), with `bars`, `counted`, `dress`, `order`, `highlights` and `tints`: what
//!     counts as changed. Frames and lines that grew, what came to lie on top, words that got or lost a line,
//!     a bar or a ground,
//! 14. `own_place`, with `blocks`: small moves by which something got another place among its neighbours; numbers
//!     of a list that counted on are at least shifted too,
//! 15. `spots`, `regions`, `pieces`, `notes`, `reordered`, `causes`: what the reader gets.

mod align;
mod bars;
mod belong;
mod blocks;
mod borders;
mod causes;
mod citations;
mod counted;
mod dress;
mod frames;
mod gaps;
mod heads;
mod highlights;
mod items;
mod labels;
mod leaders;
mod lines;
mod links;
mod list_numbers;
mod marks;
mod noise;
mod notes;
mod objects;
mod order;
mod own_numbers;
mod own_place;
mod page_numbers;
mod page_words;
mod partners;
mod parts;
mod pieces;
mod references;
mod regions;
mod reordered;
mod rows;
mod rules;
mod runs;
mod signs;
mod slots;
mod spots;
mod stays;
mod stripes;
mod tints;
mod totals;
mod travel;
mod twins;
mod underlines;
mod wording;
mod wraps;

use std::collections::{BTreeMap, BTreeSet};

use difftych_model::Document;

pub use align::align;
pub use belong::{Belong, Part};
use counted::Counted;
use items::{Keys, Side};
use links::{Link, Links, far};
use marks::Marks;
pub use noise::Quiet;
use noise::{Facts, Ruled};
use notes::Noted;
use partners::Search;
use regions::Mark;
use rules::Rules;
use spots::View;

use crate::Level;
use crate::compare::{Pages, Rule, Settings};
use crate::look;
use crate::pages::Running;
use crate::result::{Note, Region, Sides};

/// A drawing whose smaller side is no longer is a line, in pt.
const THIN: f32 = 3.0;
/// Nobody sees that a drawing is larger or smaller by so little, in pt.
const UNSEEN: f32 = 1.0;
/// Lines whose ends are at the same places within so much have the same ends, in pt.
const SAME_END: f32 = 0.5;
/// So far may a thing reach out of a box and still lie in it, in pt.
const INSIDE: f32 = 1.0;

/// A shift of exactly the limit counts, and rounding must not undo that, in pt.
const ROUNDING: f32 = 0.03;

/// What there is to say about one pair of pages.
#[derive(Debug, Default)]
pub struct Findings {
    pub regions: Sides<Vec<Region>>,
    pub notes: Vec<Note>,
}

/// Compares pairs of pages that differ, from 0, and gives notes for all of them together. Pages in
/// `alone` have no partner; text may have come from them or gone there. `belong` tells which
/// pages belong together, also those that look the same.
pub fn compare(
    pairs: &[(usize, usize)],
    alone: &Sides<Vec<usize>>,
    (before, after): (&Pages, &Pages),
    (documents, belong): (Sides<&Document>, &Belong<'_>),
    settings: &Settings,
) -> (Vec<Findings>, Vec<Note>) {
    if pairs.is_empty() {
        return Default::default();
    }
    let groups = groups(pairs, alone);
    let mut keys = Keys::default();
    let mut running = Running::default();
    [before, after].into_iter().for_each(|pages| running.add(pages));
    let sheets = frames::sheets(Sides { before, after }, &groups);
    let old = Side::new(before, &groups.before, sheets.before, &running, &mut keys);
    let new = Side::new(after, &groups.after, sheets.after, &running, &mut keys);
    let mut links = Links::new(&old, &new);
    links.belong = Some(belong);
    let named = |side: usize| settings.pairs.iter().map(|pair| pair[side]).collect();
    let named = Sides { before: named(0), after: named(1) };
    runs::join(&mut links);
    links.check("runs");
    lines::join(&mut links, &named);
    links.check("lines");
    let search = Search::new(&links);
    search.sure(&mut links);
    links.check("sure partners");
    stays::settle(&mut links, &search.index, pairs);
    links.check("stays");
    travel::find(&mut links, &search, &named);
    links.check("travel");
    search.rest(&mut links);
    links.check("other partners");
    wraps::fill(&mut links);
    links.check("wraps");
    gaps::fill(&mut links);
    links.check("gaps");
    let entries = leaders::settle(&mut links);
    links.check("leaders");
    let facts = Facts { documents, belong, running: &running, entries: &entries };
    let ruled = noise::ignore(&mut links, &facts, pairs, settings);
    links.check("noise");
    let rules = Sides { before: Rules::new(&old), after: Rules::new(&new) };
    let mut borders = borders::settle(&mut links, &rules);
    links.check("borders");
    let stripes = stripes::settle(&mut links, &rules, &mut borders);
    links.check("stripes");
    let lines = underlines::settle(&mut links, pairs);
    links.check("underlines");
    let counted = Counted::new(&links, &ruled);
    marks::join_resized(&mut links, &borders, &counted, pairs);
    links.check("marks");
    let marks = Marks::new(&links, &borders, (stripes, lines), &counted, pairs);
    let limit = settings.shift_limit - ROUNDING;
    let mut placed = own_place::find(&links, &marks, pairs, limit);
    noise::push_counted(&links, &ruled, &mut placed);
    let of_pages = pairs.iter().copied().collect();
    let levels =
        Levels { links: &links, marks: &marks, placed: &placed, limit, pairs: of_pages, ruled: &ruled };
    (pairs.iter().map(|(i, j)| levels.findings(*i, *j)).collect(), causes::notes(&links))
}

/// Whether the rules that are on need the pages that look the same as well.
pub fn need_more(documents: Sides<&Document>, before: &Pages, after: &Pages, settings: &Settings) -> bool {
    let is_on = |rule| !settings.without.contains(&rule);
    is_on(Rule::Citations) && citations::need_more(documents, before, after)
        || is_on(Rule::PageNumbers) && page_numbers::need_more(before, after)
}

/// Gives pages that are in pairs with each other the same number.
fn groups(pairs: &[(usize, usize)], alone: &Sides<Vec<usize>>) -> Sides<BTreeMap<usize, usize>> {
    let mut groups: Sides<BTreeMap<usize, usize>> = Sides::default();
    for (n, (i, j)) in pairs.iter().enumerate() {
        let known = [groups.before.get(i).copied(), groups.after.get(j).copied()];
        let group = known.into_iter().flatten().min().unwrap_or(n);
        for old in known.into_iter().flatten().filter(|old| *old != group) {
            let all = groups.before.values_mut().chain(groups.after.values_mut());
            all.filter(|one| **one == old).for_each(|one| *one = group);
        }
        groups.before.insert(*i, group);
        groups.after.insert(*j, group);
    }
    let mut next = pairs.len();
    for (side, pages) in [(&mut groups.before, &alone.before), (&mut groups.after, &alone.after)] {
        for page in pages {
            side.entry(*page).or_insert(next);
            next += 1;
        }
    }
    groups
}

struct Levels<'s, 'l, 'a> {
    links: &'l Links<'s, 'a>,
    marks: &'l Marks,
    /// What got another place by a move below the limit, and numbers of a list that counted on.
    placed: &'l Sides<Vec<bool>>,
    limit: f32,
    pairs: BTreeSet<(usize, usize)>,
    ruled: &'l [Ruled],
}

impl Levels<'_, '_, '_> {
    fn findings(&self, i: usize, j: usize) -> Findings {
        let (before, after) = (self.links.sides.before, self.links.sides.after);
        let old = |item: usize| {
            let pair = |other: usize| (i, other);
            self.mark(
                self.links.before()[item],
                [&self.marks.changed.before, &self.marks.quiet.before, &self.placed.before]
                    .map(|all| all[item]),
                (after, j),
                pair,
            )
        };
        let new = |item: usize| {
            let pair = |other: usize| (other, j);
            self.mark(
                self.links.after()[item],
                [&self.marks.changed.after, &self.marks.quiet.after, &self.placed.after].map(|all| all[item]),
                (before, i),
                pair,
            )
        };
        let partners: Sides<Vec<usize>> = Sides {
            before: self.pairs.iter().filter(|pair| pair.1 == j).map(|pair| pair.0).collect(),
            after: self.pairs.iter().filter(|pair| pair.0 == i).map(|pair| pair.1).collect(),
        };
        let spots = Sides {
            before: View { here: after, there: before, links: self.links.after(), back: self.links.before() }
                .spots(j, i, &partners.before),
            after: View { here: before, there: after, links: self.links.before(), back: self.links.after() }
                .spots(i, j, &partners.after),
        };
        let mut regions = Sides {
            before: regions::regions(before, i, (old, &self.marks.lit.before), spots.before),
            after: regions::regions(after, j, (new, &self.marks.lit.after), spots.after),
        };
        let ground = |side: &Side<'_>, page: usize| side.grounds.get(&page).cloned().unwrap_or_default();
        if !look::same_ground(&ground(before, i), &ground(after, j)) {
            for (side, page, regions) in [(before, i, &mut regions.before), (after, j, &mut regions.after)] {
                let all = side.read.get(&page).map(|page| page.drawing.frame);
                *regions = all
                    .into_iter()
                    .map(|area| Region { area, level: Level::Changed, by: None, other_page: None })
                    .collect();
            }
        }
        let noted = Noted { links: self.links, marks: self.marks, placed: self.placed, limit: self.limit };
        let mut notes = noise::notes(self.ruled, (i, j), &self.pairs);
        notes.extend(noted.notes(i, j, &regions));
        Findings { notes, regions }
    }

    fn mark(
        &self,
        link: Option<Link>,
        [is_changed, is_quiet, is_placed]: [bool; 3],
        (other, page): (&Side<'_>, usize),
        pair: impl Fn(usize) -> (usize, usize),
    ) -> Mark {
        if is_changed {
            return Mark::CHANGED;
        }
        let Some(link) = link.filter(|_| !is_quiet) else { return Mark::NONE };
        let there = other.items[link.item].page;
        let is_far = far(link.by) >= self.limit || is_placed;
        if there == page {
            if is_far {
                Mark { level: Level::Shifted, by: Some(link.by), other_page: None }
            } else {
                Mark::NONE
            }
        } else if !is_far && self.pairs.contains(&pair(there)) {
            // The pair with that page says that it stayed.
            Mark::NONE
        } else {
            Mark { level: Level::Shifted, by: None, other_page: Some(there + 1) }
        }
    }
}
