//! The rows of a table that has no lines but one, such as the line below its head.
//!
//! Three lines with the same ends make a table, one line does not. It could as well be an underline or
//! the bar of a fraction. The columns tell: a space that goes through all rows above and below the
//! line, wider than the space between two words.

use difftych_model::Rect;

use super::items::Side;
use super::rules::{Rule, size};

/// The space between two columns is at least so wide, in em. That between two words is a third.
const COLUMN: f32 = 0.36;
/// Words whose baselines differ by no more stand in one row, in em.
const ROW: f32 = 0.2;
/// So near is the next row, in em.
const NEAR: f32 = 2.0;

/// What the rows found so far have in common.
#[derive(Default)]
struct Rows {
    /// The spaces between the columns, from left to right.
    spaces: Vec<[f32; 2]>,
    area: Option<Rect>,
    /// The rows with words on both sides of such a space.
    full: usize,
}

/// The box around the rows above and below a level line, if they are those of a table.
pub fn rows_at(side: &Side<'_>, line: &Rule) -> Option<Rect> {
    if !line.is_level || line.is_band {
        return None;
    }
    let middle = |i: usize| side.items[i].area.middle();
    let is_there =
        |i: &usize| side.items[*i].is_word() && (line.area.left..=line.area.right).contains(&middle(*i).x);
    let mut words: Vec<usize> = side.on(line.page).filter(is_there).collect();
    let down = |i: usize| side.items[i].at.y;
    words.sort_by(|a, b| down(*a).total_cmp(&down(*b)).then(a.cmp(b)));
    let in_row = |a: &usize, b: &usize| down(*b) - down(*a) <= ROW * size(side, *a);
    let lines: Vec<&[usize]> = words.chunk_by(in_row).collect();
    let split = lines.partition_point(|row| middle(row[0]).y < line.area.middle().y);
    let mut rows = Rows::default();
    rows.add(side, line.area, lines[..split].iter().rev());
    rows.add(side, line.area, lines[split..].iter());
    rows.area.filter(|_| rows.full > 1).map(|area| area.union(&line.area))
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
                between(&areas, em)
            } else {
                self.spaces.iter().flat_map(|space| left_of(*space, &areas, em)).collect()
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
                self.area = Some(self.area.map_or(all, |known| known.union(&all)));
            }
        }
    }
}

/// The wide spaces between words in a row.
fn between(areas: &[Rect], em: f32) -> Vec<[f32; 2]> {
    let Some([first, last]) = areas.first().zip(areas.last()).map(|(a, b)| [a.left, b.right]) else {
        return Vec::new();
    };
    left_of([first, last], areas, em)
}

/// What the words of a row leave of a space, in parts that are still wide. The words go from left to
/// right.
fn left_of([from, to]: [f32; 2], areas: &[Rect], em: f32) -> Vec<[f32; 2]> {
    let mut found = Vec::new();
    let mut at = from;
    for area in areas {
        found.push([at, area.left.min(to)]);
        at = at.max(area.right);
    }
    found.push([at, to]);
    found.retain(|[from, to]| to - from >= COLUMN * em);
    found
}
