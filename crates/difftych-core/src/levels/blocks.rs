//! Lines one below the other that moved sideways together, and whether they are a whole block.
//!
//! A list, a quotation or a listing that gets another margin says the same as before. Lines that get
//! another indent among the lines of their own block may not. Only the space around them tells the two
//! apart: a block has more of it at its ends than its lines have between them. When it does not tell, they
//! count as lines within a block.

use std::collections::{HashMap, HashSet};

use difftych_model::{Rect, Word};

use super::items::{Side, is_drawn};

/// Lines went the same way across when it differs by no more, in pt.
const SAME_WAY: f32 = 0.3;
/// Baselines in one row differ by no more, in em.
const LEVEL: f32 = 0.2;
/// The next line of a run is at most so far below, in em: two empty lines may lie between.
const NEXT: f32 = 4.5;
/// Space that is wider by less may be stretched, in pt.
const WIDER: f32 = 1.0;
/// Empty lines are as high as the others, up to this, in pt.
const GRID: f32 = 0.25;
/// Columns that are so near do not overlap, in pt.
const TOUCH: f32 = 0.5;
/// Lines one below the other share less height, in pt.
const SHARED: f32 = 1.0;
const BULLETS: &str = "•◦▪▫‣▸▹►▻●○■□·∙⋅∗*-–—−";

struct Line {
    items: Vec<usize>,
    area: Rect,
    /// Where its first word starts.
    left: f32,
    /// The baseline and the size of its longest word.
    down: f32,
    size: f32,
    /// Whether it starts with a bullet or a number.
    is_item: bool,
    /// The line of the other side that starts with the same word.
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
        let [mut before, mut after]: [Vec<Line>; 2] = sides.map(|(side, page)| {
            side.lines.get(&page).into_iter().flatten().filter_map(|line| Line::new(side, line)).collect()
        });
        join(&mut before, &mut after, partner);
        Self { lines: [before, after] }
    }

    /// The earlier words of all lines that got another indent together with those of `starts`, which are the
    /// first words of lines. Whole blocks are left out.
    pub fn indented(&self, starts: &[usize]) -> HashSet<usize> {
        let mut found = HashSet::new();
        let mut answered = HashSet::new();
        for (number, line) in self.lines[0].iter().enumerate() {
            if !line.items.first().is_some_and(|first| starts.contains(first)) || answered.contains(&number) {
                continue;
            }
            let run = self.run(number);
            answered.extend(run.lines.iter().copied());
            if !self.is_whole(&run) {
                found.extend(run.lines.iter().flat_map(|line| &self.lines[0][*line].items));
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

    /// Whether these earlier lines are a block of their own, before and after.
    fn is_whole(&self, run: &Run) -> bool {
        let mut later = Run { lines: Vec::new(), beside: [f32::MIN, f32::MAX] };
        for line in run.lines.iter().filter_map(|line| self.lines[0][*line].partner) {
            later.add(&self.lines[1], line);
        }
        run.stands_apart(&self.lines[0]) && later.stands_apart(&self.lines[1])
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

    /// Whether there is more space above and below than within, or it is a list between other text.
    fn stands_apart(&self, lines: &[Line]) -> bool {
        let by_height = |a: &&usize, b: &&usize| lines[**a].down.total_cmp(&lines[**b].down);
        let (Some(&top), Some(&bottom)) =
            (self.lines.iter().min_by(by_height), self.lines.iter().max_by(by_height))
        else {
            return false;
        };
        let mut steps = Vec::new();
        let mut last = top;
        while last != bottom {
            let Some(next) =
                self.next(lines, last, 1.0).filter(|next| lines[*next].down <= lines[bottom].down)
            else {
                break;
            };
            // A line that went another way stands between them.
            if lines[next].partner.is_some() && !self.lines.contains(&next) {
                return false;
            }
            steps.push(lines[next].down - lines[last].down);
            last = next;
        }
        let Some(step) = steps.iter().copied().min_by(f32::total_cmp) else {
            return false;
        };
        let widest = steps.iter().copied().fold(step, f32::max);
        let ends = [self.next(lines, top, -1.0), self.next(lines, bottom, 1.0)];
        let is_list = |line: usize| self.head(lines, line, step).is_some_and(|head| lines[head].is_item);
        if ends[0].is_some_and(is_list) || ends[1].is_some_and(|line| lines[line].is_item) {
            return false;
        }
        // As far away as after one or more empty lines.
        let is_even = |gap: f32| (gap - (gap / step).round() * step).abs() <= GRID;
        let is_apart = |(end, own): (Option<usize>, usize)| {
            end.is_none_or(|end| {
                let gap = (lines[end].down - lines[own].down).abs();
                let is_wider = gap > widest + WIDER || steps.iter().all(|step| is_even(*step));
                !lines[own].is_near(&lines[end]) || gap > step + WIDER && !is_even(gap) && is_wider
            })
        };
        ends.into_iter().zip([top, bottom]).all(is_apart) || self.is_list(lines)
    }

    /// Whether each line that starts as far left as any starts an item.
    fn is_list(&self, lines: &[Line]) -> bool {
        let own = || self.lines.iter().map(|line| &lines[*line]);
        let left = own().map(|line| line.left).fold(f32::MAX, f32::min);
        own().filter(|line| line.left <= left + TOUCH).all(|line| line.is_item)
    }

    /// The first line of the paragraph above the run that ends with `line`, or the item it belongs to.
    fn head(&self, lines: &[Line], line: usize, step: f32) -> Option<usize> {
        let mut head = line;
        while !lines[head].is_item {
            let above = self.next(lines, head, -1.0);
            match above.filter(|above| lines[head].down - lines[*above].down <= step + WIDER) {
                Some(above) => head = above,
                None => return None,
            }
        }
        Some(head)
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
            is_item: words().next().is_some_and(starts_item),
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

/// Gives the lines that start with the same word each other as partners.
fn join(before: &mut [Line], after: &mut [Line], partner: impl Fn(usize) -> Option<usize>) {
    let starts: HashMap<usize, usize> =
        after.iter().enumerate().filter_map(|(number, line)| Some((*line.items.first()?, number))).collect();
    for (number, line) in before.iter_mut().enumerate() {
        let first = line.items.first().and_then(|first| partner(*first));
        line.partner = first.and_then(|first| starts.get(&first).copied());
        if let Some(other) = line.partner {
            after[other].partner = Some(number);
        }
    }
}

/// Whether a word is a bullet or a number such as 3., b) or (iv).
fn starts_item(word: &Word) -> bool {
    let text = word.text.as_str();
    let label = text.strip_suffix(['.', ')']).map(|text| text.trim_start_matches('('));
    let is_label = |label: &str| {
        let is_letter = label.chars().count() == 1 && label.chars().all(char::is_alphabetic);
        // A year is no number of an item.
        let is_of = |signs: &str| label.len() <= 3 && label.chars().all(|sign| signs.contains(sign));
        !label.is_empty() && (is_letter || is_of("0123456789") || is_of("ivx"))
    };
    is_drawn(word) || text.chars().all(|sign| BULLETS.contains(sign)) || label.is_some_and(is_label)
}

#[cfg(test)]
impl Blocks {
    /// Adds a line of 10 pt that is one word before and after.
    pub fn add(&mut self, item: usize, areas: [Rect; 2]) {
        let partner = Some(self.lines[0].len());
        for (lines, area) in self.lines.iter_mut().zip(areas) {
            let (left, down) = (area.left, area.bottom);
            lines.push(Line { items: vec![item], area, left, down, size: 10.0, is_item: false, partner });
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

    /// Two lines go 6 pt to the right between two that stay `gap` away.
    fn between(gaps: [f32; 2]) -> Blocks {
        let down = 100.0 + gaps[0];
        blocks(&[
            (0.0, 100.0, 0.0),
            (0.0, down, 6.0),
            (0.0, down + 12.0, 6.0),
            (0.0, down + 12.0 + gaps[1], 0.0),
        ])
    }

    #[test]
    fn a_block_with_space_around_it_gets_no_other_indent() {
        assert!(indented(&between([18.0, 18.0]), 1).is_empty());
    }

    #[test]
    fn lines_within_a_block_get_one_answer() {
        for gaps in [[12.0, 12.0], [12.0, 18.0], [18.0, 12.0]] {
            assert_eq!(indented(&between(gaps), 1), [1, 2]);
            assert_eq!(indented(&between(gaps), 2), [1, 2]);
        }
    }

    #[test]
    fn space_that_is_hardly_wider_or_also_within_does_not_tell_a_block() {
        assert_eq!(indented(&between([12.6, 18.0]), 1), [1, 2]);
        let lines = [(0.0, 101.0, 0.0), (0.0, 118.0, 6.0), (0.0, 130.0, 6.0), (0.0, 147.0, 6.0)];
        assert_eq!(indented(&blocks(&[&lines[..], &[(0.0, 164.0, 0.0)]].concat()), 1), [1, 2, 3]);
    }

    #[test]
    fn a_line_far_below_gets_its_own_answer() {
        let lines = [(0.0, 100.0, 0.0), (0.0, 112.0, 6.0), (0.0, 124.0, 6.0), (0.0, 224.0, 6.0)];
        assert_eq!(indented(&blocks(&lines), 1), [1, 2]);
    }

    #[test]
    fn empty_lines_are_no_space_around_a_block() {
        assert_eq!(indented(&between([24.0, 24.0]), 1), [1, 2]);
        assert_eq!(indented(&between([18.0, 24.0]), 1), [1, 2]);
    }

    #[test]
    fn empty_lines_within_a_block_do_not_divide_it() {
        let lines = [(0.0, 100.0, 0.0), (0.0, 118.0, 6.0), (0.0, 130.0, 6.0), (0.0, 154.0, 6.0)];
        assert!(indented(&blocks(&[&lines[..], &[(0.0, 172.0, 0.0)]].concat()), 3).is_empty());
    }

    #[test]
    fn a_line_alone_is_no_block() {
        let lines = [(0.0, 100.0, 0.0), (0.0, 118.0, 6.0), (0.0, 136.0, 0.0)];
        assert_eq!(indented(&blocks(&lines), 1), [1]);
    }

    #[test]
    fn a_block_needs_space_around_it_on_both_sides() {
        for side in 0..2 {
            let mut blocks = between([18.0, 18.0]);
            blocks.lines[side][0].down = 106.0;
            assert_eq!(indented(&blocks, 1), [1, 2]);
        }
    }

    #[test]
    fn a_new_line_does_not_divide_a_block_but_closes_it_in() {
        let lines = [(0.0, 100.0, 0.0), (0.0, 118.0, 6.0), (0.0, 130.0, 6.0), (0.0, 142.0, 6.0)];
        let mut inside = blocks(&[&lines[..], &[(0.0, 160.0, 0.0)]].concat());
        (0..2).for_each(|side| inside.lines[side][2].partner = None);
        assert!(indented(&inside, 1).is_empty());
        let mut at_the_top = blocks(&[&lines[..], &[(0.0, 160.0, 0.0)]].concat());
        (0..2).for_each(|side| at_the_top.lines[side][1].partner = None);
        assert_eq!(indented(&at_the_top, 2), [2, 3]);
    }

    #[test]
    fn a_line_that_stays_between_the_later_ones_closes_them_in() {
        let mut blocks = between([18.0, 18.0]);
        blocks.lines[1][3].down = 123.0;
        assert_eq!(indented(&blocks, 1), [1, 2]);
    }

    #[test]
    fn a_column_beside_a_block_says_nothing() {
        // Columns to the right and to the left, with other baselines.
        for beside in [80.0, -80.0] {
            let mut lines = vec![(0.0, 100.0, 0.0), (0.0, 118.0, 6.0), (0.0, 130.0, 6.0), (0.0, 148.0, 0.0)];
            lines.extend((0..8).map(|line| (beside, 85.0 + 12.0 * line as f32, 0.0)));
            assert!(indented(&blocks(&lines), 1).is_empty());
            lines[3].1 = 142.0;
            assert_eq!(indented(&blocks(&lines), 1), [1, 2]);
        }
    }

    #[test]
    fn a_line_far_below_does_not_close_a_block_in() {
        let lines = |foot: f32| [(0.0, 100.0, 0.0), (0.0, 118.0, 6.0), (0.0, 130.0, 6.0), (0.0, foot, 0.0)];
        assert!(indented(&blocks(&lines(130.0 + 20.0 * 12.0)), 1).is_empty());
        assert_eq!(indented(&blocks(&lines(130.0 + 2.0 * 12.0)), 1), [1, 2]);
    }

    /// Two items with as much space between them as around them.
    #[test]
    fn a_whole_list_is_known_by_its_bullets() {
        let items = |bullets: &[usize]| {
            let mut blocks = between([12.0, 12.0]);
            for (side, line) in
                [0, 1].into_iter().flat_map(|side| bullets.iter().map(move |line| (side, *line)))
            {
                blocks.lines[side][line].is_item = true;
            }
            indented(&blocks, 1)
        };
        assert!(items(&[1, 2]).is_empty());
        assert_eq!(items(&[1]), [1, 2]);
        assert_eq!(items(&[0, 1, 2]), [1, 2]);
        assert_eq!(items(&[1, 2, 3]), [1, 2]);
    }

    #[test]
    fn an_item_among_others_is_no_block() {
        // The item above has a second line.
        let lines = [(0.0, 88.0, 0.0), (10.0, 100.0, 0.0), (0.0, 118.0, 6.0), (10.0, 130.0, 6.0)];
        let mut blocks = blocks(&[&lines[..], &[(0.0, 148.0, 0.0)]].concat());
        assert!(indented(&blocks, 2).is_empty());
        (0..2).for_each(|side| blocks.lines[side][0].is_item = true);
        assert_eq!(indented(&blocks, 2), [2, 3]);
    }

    #[test]
    fn bullets_and_numbers_start_items() {
        let starts = |text: &str| {
            let at = difftych_model::Point::new(0.0, 0.0);
            let ink = Rect::new(0.0, 0.0, 5.0, 5.0);
            let word = Word {
                text: text.into(),
                elements: vec![],
                origin: at,
                end: at,
                size: 9.0,
                ink,
                hidden: false,
            };
            starts_item(&word)
        };
        assert!(["•", "–", "3.", "12)", "b)", "(iv)", "A."].into_iter().all(starts));
        assert!(!["ice.", "a", "}", "#", "log(a)", ")", "2024.", "3"].into_iter().any(starts));
    }
}
