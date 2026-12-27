//! Tables with room for one stripe, before and after.
//!
//! A single ground could as well be a highlight. It is taken for a stripe when it stays at its place in
//! the table while the rows go on, and when no second stripe would fit.

use std::collections::BTreeSet;
use std::mem::replace;

use difftych_model::{Paint, Rect};

use super::super::rows::rows_in;
use super::super::rules::Table;
use super::{Fate, Half, ROW, paint};

/// So many rows stand above a stripe at most, or there would be a second one: the head and one row.
const ABOVE: usize = 2;
/// The same below it.
const BELOW: usize = 1;

/// So many lines make the borders of a table. Two may stand around a single row.
const LINES: usize = 3;
/// Grounds reach over the borders by no more, in pt.
const TOUCH: f32 = 1.5;

/// The only ground of the rows below the head.
struct Single<'a> {
    band: usize,
    color: &'a Paint,
    /// The ground of the head.
    head: Option<usize>,
    rows_above: usize,
}

/// Makes striped tables of those whose only stripe went from one row to another.
pub fn find<'a>(old: &mut Half<'_, '_, 'a>, new: &mut Half<'_, '_, 'a>) {
    let news = new.singles();
    for before in old.singles() {
        for after in &news {
            if !is_one_place(&before, after, old, new) {
                continue;
            }
            let was = [old.set_stripes(&before, true), new.set_stripes(after, true)];
            let alternates = matches!(old.fate(before.band, new), Fate::Alternates(_))
                || matches!(new.fate(after.band, old), Fate::Alternates(_));
            if alternates {
                break;
            }
            old.set_stripes(&before, was[0]);
            new.set_stripes(after, was[1]);
        }
    }
}

/// Whether two grounds have the same colour and place in one table, under the same head.
fn is_one_place(a: &Single<'_>, b: &Single<'_>, old: &Half<'_, '_, '_>, new: &Half<'_, '_, '_>) -> bool {
    let same_head = match (a.head, b.head) {
        (None, None) => true,
        (Some(a), Some(b)) => matches!(old.fate(a, new), Fate::Same(there) if there == b),
        _ => false,
    };
    a.color == b.color
        && a.rows_above == b.rows_above
        && same_head
        && (old.goes_to(a.band, new, b.band) || new.goes_to(b.band, old, a.band))
}

impl<'a> Half<'_, '_, 'a> {
    fn singles(&self) -> Vec<Single<'a>> {
        let single = |bands: &[usize]| {
            let (band, head) = match *bands {
                [band] => (band, None),
                [head, band] => (band, Some(head)),
                _ => return None,
            };
            let color = paint(self.side, self.rules.all[band].pieces[0])?;
            let [rows_above, _] = self.rows_beside(band);
            self.has_room_for_one(band).then_some(Single { band, color, head, rows_above })
        };
        self.tables.iter().filter_map(|table| single(&table.bands)).collect()
    }

    /// Whether words on a ground stand in the table of `there` in the `other` document.
    fn goes_to(&self, band: usize, other: &Half<'_, '_, '_>, there: usize) -> bool {
        let table = other.table(there);
        let area = other.head(table);
        let partners = self.rules.all[band].row.iter().filter_map(|word| self.links[*word]);
        partners
            .map(|link| &other.side.items[link.item])
            .any(|item| item.page == table.page && item.is_in(&area))
    }

    /// Whether the table of a ground is striped from now on; gives what it was.
    fn set_stripes(&mut self, single: &Single<'a>, is_striped: bool) -> bool {
        let table = &mut self.tables[self.table_of[&single.band]];
        table.stripes = if is_striped { vec![single.color] } else { vec![] };
        replace(&mut table.is_striped, is_striped)
    }

    /// The tables of a page that have lines.
    fn tables_with_lines(&self, page: usize) -> impl Iterator<Item = &Table> {
        let rules = self.rules.all[self.rules.of_page[&page].clone()].iter();
        let numbers: BTreeSet<usize> = rules.filter(|rule| !rule.is_band).map(|rule| rule.table).collect();
        numbers.into_iter().map(|table| &self.rules.tables[table])
    }

    /// Whether the rows beside a ground leave no room for a second stripe.
    pub(super) fn has_room_for_one(&self, band: usize) -> bool {
        let [above, below] = self.rows_beside(band);
        above <= ABOVE && below <= BELOW
    }

    /// The number of rows above and below a ground, up to the borders of its table if it has some, and as
    /// far as one follows the other. A line with a single cell is no row, unless the ground has no more
    /// cells: it is text beside the table or goes on with a cell.
    fn rows_beside(&self, band: usize) -> [usize; 2] {
        let rule = &self.rules.all[band];
        let (area, high) = (rule.area, rule.area.height());
        let within = |table: &&Table| table.rules.len() >= LINES && table.area.contains(&area, TOUCH);
        let all_high = Rect { top: f32::MIN, bottom: f32::MAX, ..area };
        let table = self.tables_with_lines(rule.page).find(within).map_or(all_high, |table| table.area);
        let lines = rows_in(self.side, rule.page, &table);
        let fewest = self.cells_of(&rule.row).min(2);
        let count = |lines: &mut dyn Iterator<Item = &Vec<usize>>| {
            let mut last = area.middle().y;
            let mut rows = 0;
            for line in lines {
                let down = self.side.items[line[0]].area.middle().y;
                if (down - last).abs() > ROW[1] * high {
                    break;
                }
                last = down;
                rows += usize::from(self.cells_of(line) >= fewest);
            }
            rows
        };
        let is_above = |line: &&Vec<usize>| self.side.items[line[0]].area.middle().y < area.top;
        let is_below = |line: &&Vec<usize>| self.side.items[line[0]].area.middle().y > area.bottom;
        [count(&mut lines.iter().rev().filter(is_above)), count(&mut lines.iter().filter(is_below))]
    }
}
