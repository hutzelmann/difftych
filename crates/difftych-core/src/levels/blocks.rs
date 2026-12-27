//! Lines one below the other that moved sideways together.
//!
//! They may be a list or a listing with another margin, or lines of code that got another indent. The page
//! does not tell the two apart, so all of them get one answer.

use std::collections::{HashMap, HashSet};

use difftych_model::Rect;

use super::items::Side;

/// Lines went the same way across when it differs by no more, in pt.
const SAME_WAY: f32 = 0.3;
/// Baselines in one row differ by no more, in em.
const LEVEL: f32 = 0.2;
/// The next line of a run is at most so far below, in em: two empty lines may lie between.
const NEXT: f32 = 4.5;
/// Columns that are so near do not overlap, in pt.
const TOUCH: f32 = 0.5;
/// Lines one below the other share less height, in pt.
const SHARED: f32 = 1.0;

struct Line {
    items: Vec<usize>,
    area: Rect,
    /// Where its first word starts.
    left: f32,
    /// The baseline and the size of its longest word.
    down: f32,
    size: f32,
    /// For an earlier line the later one that starts with the same word.
    partner: Option<usize>,
}

/// The lines of a page before and after.
#[derive(Default)]
pub struct Blocks {
    lines: [Vec<Line>; 2],
}

/// Some lines, and where the columns beside them end and start.
struct Run {
    lines: Vec<usize>,
    beside: [f32; 2],
}

impl Blocks {
    /// `partner` gives the later word for an earlier one that looks the same.
    pub fn new(sides: [(&Side<'_>, usize); 2], partner: impl Fn(usize) -> Option<usize>) -> Self {
        let [mut before, after]: [Vec<Line>; 2] = sides.map(|(side, page)| {
            side.lines.get(&page).into_iter().flatten().filter_map(|line| Line::new(side, line)).collect()
        });
        join(&mut before, &after, partner);
        Self { lines: [before, after] }
    }

    /// The earlier words of all lines that got another indent together with those of `starts`, which are the
    /// first words of lines.
    pub fn indented(&self, starts: &[usize]) -> HashSet<usize> {
        let mut found = HashSet::new();
        for (number, line) in self.lines[0].iter().enumerate() {
            if line.items.first().is_some_and(|first| starts.contains(first) && !found.contains(first)) {
                found.extend(self.run(number).lines.iter().flat_map(|line| &self.lines[0][*line].items));
            }
        }
        found
    }

    /// How far across an earlier line went.
    fn across(&self, line: usize) -> Option<f32> {
        let line = &self.lines[0][line];
        Some(self.lines[1][line.partner?].left - line.left)
    }

    /// The lines above and below an earlier one that went the same way. New and changed lines may stand
    /// between them.
    fn run(&self, start: usize) -> Run {
        let lines = &self.lines[0];
        let mut run = Run { lines: Vec::new(), beside: [f32::MIN, f32::MAX] };
        run.add(lines, start);
        let Some(way) = self.across(start) else { return run };
        for sign in [-1.0, 1.0] {
            let mut last = start;
            while let Some(next) = run.next(lines, last, sign) {
                if !lines[last].is_near(&lines[next]) {
                    break;
                }
                match self.across(next) {
                    Some(across) if (across - way).abs() <= SAME_WAY => run.add(lines, next),
                    Some(_) => break,
                    None => {}
                }
                last = next;
            }
        }
        run
    }
}

impl Run {
    fn add(&mut self, lines: &[Line], number: usize) {
        let own = &lines[number];
        for other in lines.iter().filter(|other| own.is_beside(other)) {
            if other.area.right <= own.area.left {
                self.beside[0] = self.beside[0].max(other.area.right);
            } else if other.area.left >= own.area.right {
                self.beside[1] = self.beside[1].min(other.area.left);
            }
        }
        self.lines.push(number);
    }

    /// The nearest line above, for a `sign` of -1, or below, but not one in a column beside the run.
    fn next(&self, lines: &[Line], from: usize, sign: f32) -> Option<usize> {
        let [left, right] = self.beside;
        let gap = |line: &Line| (line.down - lines[from].down) * sign;
        let is_next = |line: &Line| {
            gap(line) > 0.0
                && !line.is_level(&lines[from])
                && line.area.right > left + TOUCH
                && line.area.left < right - TOUCH
        };
        let next = (0..lines.len()).filter(|line| is_next(&lines[*line]));
        next.min_by(|a, b| gap(&lines[*a]).total_cmp(&gap(&lines[*b])))
    }
}

impl Line {
    fn new(side: &Side<'_>, items: &[usize]) -> Option<Self> {
        let words = || items.iter().filter_map(|item| side.word(*item));
        let longest = words().max_by_key(|word| word.text.chars().count())?;
        let areas = items.iter().map(|item| side.items[*item].area);
        Some(Self {
            items: items.to_vec(),
            area: areas.reduce(|a, b| a.union(&b))?,
            left: side.items[*items.first()?].area.left,
            down: longest.origin.y,
            size: longest.size,
            partner: None,
        })
    }

    fn is_near(&self, other: &Self) -> bool {
        (self.down - other.down).abs() <= NEXT * self.size
    }

    /// Whether they share some height. Columns side by side may have other baselines.
    fn is_beside(&self, other: &Self) -> bool {
        self.area.bottom.min(other.area.bottom) - self.area.top.max(other.area.top) > SHARED
    }

    fn is_level(&self, other: &Self) -> bool {
        (self.down - other.down).abs() <= LEVEL * self.size.min(other.size)
    }
}

/// Gives each earlier line the later one that starts with the same word.
fn join(before: &mut [Line], after: &[Line], partner: impl Fn(usize) -> Option<usize>) {
    let starts: HashMap<usize, usize> =
        after.iter().enumerate().filter_map(|(number, line)| Some((*line.items.first()?, number))).collect();
    for line in before {
        let first = line.items.first().and_then(|first| partner(*first));
        line.partner = first.and_then(|first| starts.get(&first).copied());
    }
}

#[cfg(test)]
impl Blocks {
    /// Adds a line of 10 pt that is one word before and after.
    pub fn add(&mut self, item: usize, areas: [Rect; 2]) {
        let partner = Some(self.lines[0].len());
        for (lines, area) in self.lines.iter_mut().zip(areas) {
            let (left, down) = (area.left, area.bottom);
            lines.push(Line { items: vec![item], area, left, down, size: 10.0, partner });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines of 10 pt, each with one word: where it starts, its baseline, how far across it goes.
    fn blocks(lines: &[(f32, f32, f32)]) -> Blocks {
        let mut blocks = Blocks::default();
        for (number, (left, down, by)) in lines.iter().enumerate() {
            let area = |left: f32| Rect::new(left, down - 7.0, left + 50.0, *down);
            blocks.add(number, [area(*left), area(left + by)]);
        }
        blocks
    }

    fn indented(blocks: &Blocks, start: usize) -> Vec<usize> {
        let mut found: Vec<usize> = blocks.indented(&[start]).into_iter().collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn lines_that_go_together_get_one_answer() {
        let lines =
            [(0.0, 100.0, 0.0), (0.0, 112.0, 6.0), (9.0, 124.0, 6.0), (0.0, 148.0, 6.0), (0.0, 160.0, 0.0)];
        for start in 1..4 {
            assert_eq!(indented(&blocks(&lines), start), [1, 2, 3]);
        }
    }

    #[test]
    fn a_line_that_went_another_way_ends_them() {
        let lines = [(0.0, 100.0, 6.0), (0.0, 112.0, 4.0), (0.0, 124.0, 6.0)];
        assert_eq!(indented(&blocks(&lines), 0), [0]);
        assert_eq!(indented(&blocks(&lines), 2), [2]);
    }

    #[test]
    fn a_line_far_below_gets_its_own_answer() {
        let lines = [(0.0, 100.0, 0.0), (0.0, 112.0, 6.0), (0.0, 124.0, 6.0), (0.0, 224.0, 6.0)];
        assert_eq!(indented(&blocks(&lines), 1), [1, 2]);
    }

    #[test]
    fn a_new_line_among_them_does_not_divide_them() {
        let mut blocks = blocks(&[(0.0, 100.0, 6.0), (0.0, 112.0, 6.0), (0.0, 124.0, 6.0)]);
        blocks.lines[0][1].partner = None;
        assert_eq!(indented(&blocks, 0), [0, 2]);
    }

    #[test]
    fn what_stands_in_the_row_of_a_new_line_does_not_divide_them() {
        let mut blocks =
            blocks(&[(0.0, 100.0, 6.0), (0.0, 112.0, 6.0), (80.0, 113.0, 0.0), (0.0, 124.0, 6.0)]);
        blocks.lines[0][1].partner = None;
        assert_eq!(indented(&blocks, 0), [0, 3]);
    }

    #[test]
    fn a_column_beside_them_does_not_divide_them() {
        // Columns to the right and to the left, with other baselines.
        for beside in [80.0, -80.0] {
            let mut lines = vec![(0.0, 118.0, 6.0), (0.0, 130.0, 6.0), (0.0, 142.0, 6.0)];
            lines.extend((0..8).map(|line| (beside, 85.0 + 12.0 * line as f32, 0.0)));
            assert_eq!(indented(&blocks(&lines), 0), [0, 1, 2]);
        }
    }
}
