//! Tables that go over the end of a page or column.
//!
//! Each page or column has a part of the table with its own lines. All parts are as wide as the widest cell of
//! the whole table, so a word on one page changes the lines on another one. When a row goes to the next
//! page, the upright lines get shorter here and longer there, and a table that did not go over the end
//! before has lines on the next page that it did not have.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use difftych_model::Rect;

use super::links::{Link, Links};
use super::rules::Rules;
use crate::result::Sides;

/// The columns of all parts are equally wide within so much, in pt.
const SAME: f32 = 0.5;

/// The pages and boxes of two tables that are the same one, and of their parts on the pages around if
/// both have some. The number of those that count if no row went from one of the two to another place:
/// two tables may be equally wide by chance, but hardly so on both sides when one of them grew.
pub fn parts(before: (&Rules, usize), after: (&Rules, usize)) -> (Sides<Vec<(usize, Rect)>>, usize) {
    let parts = Sides { before: of_table(before), after: of_table(after) };
    let sure = if parts.before.len() == 1 || parts.after.len() == 1 { 1 } else { usize::MAX };
    (parts, sure)
}

/// The parts of a table on its page and the pages around, itself first.
fn of_table((rules, table): (&Rules, usize)) -> Vec<(usize, Rect)> {
    let page = |table: usize| rules.all[rules.tables[table].rules[0]].page;
    let columns = &rules.tables[table].columns;
    let on_page = |page: usize| {
        let all = rules.of_page.get(&page).cloned().unwrap_or_default();
        let tables: BTreeSet<usize> =
            all.filter(|rule| rules.is_table(*rule)).map(|rule| rules.all[rule].table).collect();
        let is_part = |other: &usize| {
            let there = &rules.tables[*other].columns;
            there.len() == columns.len() && there.iter().zip(columns).all(|(a, b)| (a - b).abs() <= SAME)
        };
        tables.into_iter().filter(|other| *other != table && is_part(other)).collect::<Vec<_>>()
    };
    let is_open = |table: usize, below: bool| rules.tables[table].is_open[usize::from(below)];
    let first = page(table);
    let mut tables = vec![table];
    // In the columns of one page.
    let area = |table: usize| rules.tables[table].area;
    tables.extend(on_page(first).into_iter().filter(|other| {
        let goes_right = area(table).right <= area(*other).left;
        is_open(table, goes_right) && is_open(*other, !goes_right)
    }));
    for below in [false, true] {
        let mut last = tables.clone();
        last.retain(|table| page(*table) == first);
        let mut at = first;
        while let Some(next) = if below { Some(at + 1) } else { at.checked_sub(1) } {
            let mut found = on_page(next);
            found.retain(|other| is_open(*other, !below));
            if found.is_empty() || !last.iter().any(|table| is_open(*table, below)) {
                break;
            }
            tables.extend(&found);
            (last, at) = (found, next);
        }
    }
    tables.into_iter().map(|table| (page(table), rules.tables[table].area)).collect()
}

/// The lines without a partner that stand at the same words as a line that has its partner in another
/// part: the table goes over the end of a page only here. `joined` are the lines with partners.
pub fn continued(
    links: &Links<'_, '_>,
    rules: &Sides<Rules>,
    joined: &[(usize, usize)],
) -> Sides<Vec<usize>> {
    let ahead: BTreeMap<usize, usize> = joined.iter().copied().collect();
    let back: BTreeMap<usize, usize> = joined.iter().map(|(before, after)| (*after, *before)).collect();
    Sides {
        before: continued_in((&rules.before, &ahead, links.before()), (&rules.after, &back)),
        after: continued_in((&rules.after, &back, links.after()), (&rules.before, &ahead)),
    }
}

type Partners = BTreeMap<usize, usize>;

fn continued_in(
    (here, joined, links): (&Rules, &Partners, &[Option<Link>]),
    (there, back): (&Rules, &Partners),
) -> Vec<usize> {
    // The lines of tables there, by their words.
    let mut at: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (n, rule) in there.all.iter().enumerate().filter(|(n, _)| there.is_table(*n)) {
        for (place, words) in rule.beside.iter().enumerate() {
            words.iter().for_each(|word| at.entry((place, *word)).or_default().push(n));
        }
    }
    let is_continued = |n: usize| {
        let rule = &here.all[n];
        let goes_elsewhere =
            |other: &usize| back.get(other).is_some_and(|partner| here.all[*partner].table != rule.table);
        // A level line belongs to the row above it. Only the first one of a part has none.
        let places = if rule.is_level { 1..2 } else { 0..2 };
        (if rule.is_level { here.is_edge(n) } else { here.is_table(n) })
            && places.into_iter().any(|place| {
                let partners = rule.beside[place].iter().filter_map(|word| links[*word]);
                let mut lines = partners.filter_map(|link| at.get(&(place, link.item))).flatten();
                lines.any(|other| there.all[*other].is_level == rule.is_level && goes_elsewhere(other))
            })
    };
    let open = (0..here.all.len()).filter(|n| !joined.contains_key(n) && !here.all[*n].is_band);
    open.filter(|n| is_continued(*n)).flat_map(|n| here.all[n].pieces.iter().copied()).collect()
}
