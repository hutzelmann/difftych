//! The rows of a table that has no lines but one, such as the line below its head.
//!
//! Three lines with the same ends make a table, one line does not. It could as well be an underline or
//! the bar of a fraction. The columns tell: a space that goes through all rows above and below the
//! line, wider than the space between two words. In large type the space may be as narrow as that. Then
//! the cells must start at the same place in each row and the line must go beyond them at both ends.

use difftych_model::Rect;

use super::items::Side;
use super::rules::size;

/// The space between two columns is at least so wide, in em. That between two words is a third.
const COLUMN: f32 = 0.36;
/// The same where the cells of a column start at the same place. What is nearer is read as one word.
const NARROW: f32 = 0.18;
/// Cells start at the same place within so much, in em.
const ALIGNED: f32 = 0.05;
/// The line of a table goes beyond its cells by at least so much, an underline does not, in em.
const BEYOND: f32 = 0.05;
/// So near beside the line stand no words in the rows of its table. In running text they do, in em.
const FREE: f32 = 0.5;
/// Words whose baselines differ by no more stand in one row, in em.
const ROW: f32 = 0.2;
/// So near is the next row, in em.
const NEAR: f32 = 2.0;

/// What the rows found so far have in common.
struct Rows {
    /// Whether the spaces may be narrow and the cells behind them must start at the same place.
    is_narrow: bool,
    /// The spaces between the columns, from left to right.
    spaces: Vec<[f32; 2]>,
    area: Option<Rect>,
    /// The rows with words on both sides of such a space.
    full: usize,
    /// The largest type in them.
    em: f32,
}

/// The box around the rows above and below a level line, if they are those of a table.
pub fn rows_at(side: &Side<'_>, page: usize, line: &Rect) -> Option<Rect> {
    find(side, page, line).map(|(area, _)| area.union(line))
}

/// Whether a level line belongs to a table and not to the words above it, however near they stand.
pub fn is_in_table(side: &Side<'_>, page: usize, line: &Rect) -> bool {
    find(side, page, line).is_some_and(|(_, goes_beyond)| goes_beyond)
}

/// The rows of a table above and below a line, and whether the line goes beyond them at both ends, with
/// no more words there.
fn find(side: &Side<'_>, page: usize, line: &Rect) -> Option<(Rect, bool)> {
    let middle = |i: usize| side.items[i].area.middle();
    let is_there = |i: &usize| side.items[*i].is_word() && (line.left..=line.right).contains(&middle(*i).x);
    let mut words: Vec<usize> = side.on(page).filter(is_there).collect();
    let down = |i: usize| side.items[i].at.y;
    words.sort_by(|a, b| down(*a).total_cmp(&down(*b)).then(a.cmp(b)));
    let in_row = |a: &usize, b: &usize| down(*b) - down(*a) <= ROW * size(side, *a);
    let lines: Vec<&[usize]> = words.chunk_by(in_row).collect();
    let split = lines.partition_point(|row| middle(row[0]).y < line.middle().y);
    let rows = |is_narrow: bool| {
        let mut rows = Rows { is_narrow, spaces: Vec::new(), area: None, full: 0, em: 0.0 };
        rows.add(side, *line, lines[..split].iter().rev());
        rows.add(side, *line, lines[split..].iter());
        let area = rows.area.filter(|_| rows.full > 1)?;
        let beyond = BEYOND * rows.em;
        let goes_beyond = line.left <= area.left - beyond && line.right >= area.right + beyond;
        Some((rows.full, area, goes_beyond && is_alone(side, page, line, &area)))
    };
    // A single row with a long cell may leave a narrow space where the others leave a wide one.
    let (wide, narrow) = (rows(false), rows(true).filter(|(_, _, goes_beyond)| *goes_beyond));
    let count = |found: &Option<(usize, Rect, bool)>| found.map_or(0, |(full, _, _)| full);
    let most = if count(&narrow) > count(&wide) { narrow } else { wide };
    most.map(|(_, area, goes_beyond)| (area, goes_beyond))
}

/// Whether no words go on beside a line, in the rows above and below it.
fn is_alone(side: &Side<'_>, page: usize, line: &Rect, rows: &Rect) -> bool {
    let goes_on = |i: usize| {
        let (area, free) = (&side.items[i].area, FREE * size(side, i));
        (rows.top..=rows.bottom).contains(&area.middle().y)
            && (area.left < line.left && area.right > line.left - free
                || area.right > line.right && area.left < line.right + free)
    };
    !side.on(page).any(|i| side.items[i].is_word() && goes_on(i))
}

impl Rows {
    /// Adds rows, the nearest first, as long as one follows the other and a space goes through them. The
    /// last one must have words in two columns.
    fn add<'w>(&mut self, side: &Side<'_>, line: Rect, rows: impl Iterator<Item = &'w &'w [usize]>) {
        let (mut last, mut open) = (line, None::<Rect>);
        for row in rows {
            let mut areas: Vec<Rect> = row.iter().map(|word| side.items[*word].area).collect();
            areas.sort_by(|a, b| a.left.total_cmp(&b.left));
            let em = row.iter().map(|word| size(side, *word)).fold(0.0, f32::max);
            let Some(area) = areas.iter().copied().reduce(|all, one| all.union(&one)) else { continue };
            let spaces = if self.area.is_none() && open.is_none() {
                between(&areas, self.least() * em)
            } else {
                self.spaces.iter().flat_map(|space| self.left_of(*space, &areas, em)).collect()
            };
            let gap = (area.top - last.bottom).max(last.top - area.bottom);
            if spaces.is_empty() || gap > NEAR * em {
                break;
            }
            let is_full = spaces.iter().any(|[from, to]| area.left < *from && *to < area.right);
            (self.spaces, last) = (spaces, area);
            let all = open.map_or(area, |open| open.union(&area));
            open = Some(all);
            if is_full {
                self.full += 1;
                self.em = self.em.max(em);
                self.area = Some(self.area.map_or(all, |known| known.union(&all)));
            }
        }
    }

    /// How wide a space must be, in em.
    fn least(&self) -> f32 {
        if self.is_narrow { NARROW } else { COLUMN }
    }

    /// What the words of a row leave of a space, in parts that are still wide enough. The words go from
    /// left to right.
    fn left_of(&self, [from, to]: [f32; 2], areas: &[Rect], em: f32) -> Vec<[f32; 2]> {
        let mut found = Vec::new();
        let mut at = from;
        for area in areas {
            if !self.is_narrow || (area.left - to).abs() <= ALIGNED * em {
                found.push([at, area.left.min(to)]);
            }
            at = at.max(area.right);
        }
        found.push([at, to]);
        found.retain(|[from, to]| to - from >= self.least() * em);
        found
    }
}

/// The spaces between words in a row that are wide enough. The words go from left to right.
fn between(areas: &[Rect], least: f32) -> Vec<[f32; 2]> {
    let mut found = Vec::new();
    let mut at = f32::MAX;
    for area in areas {
        found.push([at, area.left]);
        at = if at == f32::MAX { area.right } else { at.max(area.right) };
    }
    found.retain(|[from, to]| to - from >= least);
    found
}
