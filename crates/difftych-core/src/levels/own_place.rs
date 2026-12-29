//! Things that moved by less than the shift limit and got another place among those that stayed.
//!
//! Most small moves are pushes: a word got longer or a gap wider, and what stands around goes along in
//! the old order. Others change what the page says: two steps change places, a line of code gets
//! another indent, a tick stands at another answer, a point elsewhere in its plot. So each part, that
//! is what moved together, is asked for its place: its order, its row, its indent, its figure. The
//! neighbours that tell it moved by less than the limit themselves; what went further has its mark.

mod figure;
mod indent;

use difftych_model::Rect;

use super::blocks::Blocks;
use super::items::Side;
use super::links::{Links, alike, far};
use super::marks::Marks;
use crate::result::Sides;

/// Ways that differ by less are the same, in pt.
const SAME_WAY: f32 = 0.3;
/// Smaller moves are rounding, in pt.
const ROUNDING: f32 = 0.5;
/// Nobody sees another indent or place in a figure below this, in pt.
const SEEN: f32 = 1.0;
/// Who changes places goes at least so far, by its own size. What is jumped over makes less room.
const OWN_SIZE: f32 = 0.5;
/// Words of a column end or have their middles at one place within so much, in pt.
const IN_COLUMN: f32 = 0.5;
/// The next line is at most so far away, by the height of a line.
const NEXT: f32 = 2.0;
/// Middles of things in one row differ by less, by the height of the word.
const ROW: f32 = 0.3;
/// A drawing so near to words goes with them, in pt.
const BESIDE: f32 = 8.0;
/// Pages where more would have to be compared are not looked at.
const MOST: usize = 4_000_000;

/// What moved together: words of one line with the drawings at them, or one drawing.
struct Part {
    items: Vec<usize>,
    /// Equal for parts that look the same.
    keys: Vec<u32>,
    by: [f32; 2],
    /// Its box before and after, for words without the drawings at them.
    areas: [Rect; 2],
    /// The boxes of its first word.
    first: [Rect; 2],
    /// None for a drawing.
    letters: usize,
    /// Whether these are all words of a line, before and after.
    is_line: bool,
    /// The drawing around the words, such as the circle of a node.
    around: Option<[Rect; 2]>,
}

/// A word or drawing that looks the same, with its boxes before and after.
struct Thing {
    /// Equal for things that look the same.
    key: u32,
    by: [f32; 2],
    areas: [Rect; 2],
    /// None for a drawing.
    letters: usize,
}

/// From where to where a box reaches, across or down.
pub type Range = fn(&Rect) -> [f32; 2];
pub const ACROSS: Range = |area| [area.left, area.right];
pub const DOWN: Range = |area| [area.top, area.bottom];

/// Which earlier and later items got another place by a move below `limit`.
pub fn find(links: &Links<'_, '_>, marks: &Marks, pairs: &[(usize, usize)], limit: f32) -> Sides<Vec<bool>> {
    let mut found =
        Sides { before: vec![false; links.before().len()], after: vec![false; links.after().len()] };
    for pair in pairs {
        for item in Page::new(links, marks, *pair, limit).misplaced() {
            found.before[item] = true;
            if let Some(link) = links.before()[item] {
                found.after[link.item] = true;
            }
        }
    }
    found
}

struct Page {
    parts: Vec<Part>,
    things: Vec<Thing>,
    blocks: Blocks,
    /// The boxes of what changed, before and after, also of what only grew with it.
    changed: [Vec<Rect>; 2],
    limit: f32,
}

impl Page {
    fn new(links: &Links<'_, '_>, marks: &Marks, (i, j): (usize, usize), limit: f32) -> Self {
        let (before, after) = (links.sides.before, links.sides.after);
        // The partner on this page, if both look the same and name each other.
        let partner = |item: usize| {
            let link = links.before()[item].filter(|link| after.items[link.item].page == j)?;
            let is_mutual = links.after()[link.item].is_some_and(|back| back.item == item);
            let stayed = is_mutual && !marks.changed.before[item] && !marks.changed.after[link.item];
            stayed.then_some((link.item, link.by))
        };
        let thing = |item: usize| {
            let (partner, by) = partner(item)?;
            let letters = before.word(item).map_or(0, |word| word.text.chars().count());
            let areas = [before.items[item].area, after.items[partner].area];
            Some(Thing { key: before.items[item].key, by, areas, letters })
        };
        let mut parts = in_lines((before, i), (after, j), partner, thing);
        for item in before.on(i).filter(|item| !before.items[*item].is_word()) {
            let Some(Thing { key, by, areas, .. }) = thing(item) else { continue };
            let near = areas[0].grown(BESIDE);
            let goes_with = |part: &&mut Part| {
                part.letters > 0
                    && alike(part.by, by, SAME_WAY)
                    && part.areas[0].intersection(&near).is_some()
            };
            if let Some(words) = parts.iter_mut().find(goes_with) {
                words.items.push(item);
                if areas[0].contains(&words.areas[0], SEEN) {
                    words.around = Some(areas);
                }
            } else {
                parts.push(Part {
                    items: vec![item],
                    keys: vec![key],
                    by,
                    areas,
                    first: areas,
                    letters: 0,
                    is_line: false,
                    around: None,
                });
            }
        }
        let boxes = |side: &Side<'_>, page: usize, [changed, quiet]: [&[bool]; 2]| {
            let differs = side.on(page).filter(|item| changed[*item] || quiet[*item]);
            differs.map(|item| side.items[item].area).collect()
        };
        let changed = [
            boxes(before, i, [&marks.changed.before, &marks.quiet.before]),
            boxes(after, j, [&marks.changed.after, &marks.quiet.after]),
        ];
        let things = before.on(i).filter_map(thing).collect();
        let blocks = Blocks::new([(before, i), (after, j)], |item| partner(item).map(|(partner, _)| partner));
        Self { parts, things, blocks, changed, limit }
    }

    /// The earlier items of all parts that got another place.
    fn misplaced(&self) -> Vec<usize> {
        let is_small = |part: &&Part| (ROUNDING..self.limit).contains(&far(part.by));
        let moved: Vec<&Part> = self.parts.iter().filter(is_small).collect();
        let others = self.things.len() + self.changed[0].len() + self.changed[1].len();
        if moved.is_empty() || self.parts.len() * others > MOST {
            return Vec::new();
        }
        // How far changed words pushed the lines they stand in. A column or list goes along as a whole.
        let pushed: Vec<f32> = self
            .parts
            .iter()
            .filter(|part| self.is_pushed(&part.areas, DOWN))
            .map(|part| part.by[0])
            .collect();
        let indented = moved.iter().filter(|part| self.changes_indent(part, &pushed));
        let indented = self.blocks.indented(&indented.map(|part| part.items[0]).collect::<Vec<_>>());
        let is_misplaced = |part: &&Part| {
            part.items.iter().any(|item| indented.contains(item))
                || self.changes_order(part)
                || self.changes_row(part, &pushed)
                || self.moves_in_figure(part)
                || self.frames_another(part)
        };
        moved.into_iter().filter(is_misplaced).flat_map(|part| part.items.iter().copied()).collect()
    }

    /// Whether it stands on the other side of something now, above or below, left or right. Nobody sees
    /// that things that look the same change places.
    fn changes_order(&self, part: &Part) -> bool {
        let parts = self.parts.iter().filter(|other| other.keys != part.keys);
        // A line may go with the words of another node.
        let drawings = self.things.iter().filter(|other| other.letters == 0 && part.keys != [other.key]);
        let others = parts.map(|other| (other.by, &other.areas));
        let mut others = others.chain(drawings.map(|other| (other.by, &other.areas)));
        others.any(|(by, areas)| {
            if far(by) >= self.limit {
                return false;
            }
            let old = [ACROSS, DOWN].map(|range| order(range, &part.areas[0], &areas[0]));
            let new = [ACROSS, DOWN].map(|range| order(range, &part.areas[1], &areas[1]));
            let is_turned = |axis: usize| old[axis] != 0 && old[axis] == -new[axis];
            let is_beside = |axis: usize| old[axis] == 0 || new[axis] == 0;
            let size = [part.areas[0].width(), part.areas[0].height()];
            (0..2).any(|axis| {
                is_turned(axis)
                    && part.by[axis].abs() >= OWN_SIZE * size[axis]
                    && (is_beside(1 - axis) || is_turned(1 - axis))
            })
        })
    }

    /// Whether it stood in the row of one word and stands in the row of another one above or below that.
    /// The same for columns.
    fn changes_row(&self, part: &Part, pushed: &[f32]) -> bool {
        let old = &part.areas[0];
        let goes_along = |other: &Part| {
            !std::ptr::eq(other, part)
                && alike(other.by, part.by, SAME_WAY)
                && order(ACROSS, &other.areas[0], old) == 0
                && other.areas[0].intersection(&old.grown(NEXT * old.height())).is_some()
        };
        let is_down = part.by[1].abs() > part.by[0].abs();
        // The axis it moved along, how far, its size, and the other axis.
        let (along, by, size, beside) = if is_down {
            (DOWN, part.by[1], old.height(), ACROSS)
        } else {
            (ACROSS, part.by[0], old.width(), DOWN)
        };
        if by.abs() < OWN_SIZE * size
            || self.is_pushed(&part.areas, DOWN)
            || !is_down && self.is_pushed_across(part, pushed)
            || self.parts.iter().any(goes_along)
        {
            return false;
        }
        let is_in_row = |word: &Thing, side: usize| {
            let (own, other) = (&part.areas[side], &word.areas[side]);
            let middle = |area: &Rect| along(area).iter().sum::<f32>() / 2.0;
            (middle(own) - middle(other)).abs() <= ROW * other.height() && order(beside, own, other) != 0
        };
        // A mark goes to other words, not a long line past the labels beside it.
        let is_word = |word: &&Thing| word.letters >= part.letters.max(1) && far(word.by) < self.limit;
        let words: Vec<&Thing> = self.things.iter().filter(is_word).collect();
        let left = words.iter().filter(|word| is_in_row(word, 0) && !is_in_row(word, 1));
        let reached: Vec<_> = words.iter().filter(|word| !is_in_row(word, 0) && is_in_row(word, 1)).collect();
        left.into_iter().any(|a| {
            reached.iter().any(|b| {
                alike(a.by, b.by, SAME_WAY)
                    && !alike(a.by, part.by, SAME_WAY)
                    && order(beside, &a.areas[0], &b.areas[0]) == 0
            })
        })
    }

    /// Whether something changed in the same row, or in the same column for `ACROSS`.
    fn is_pushed(&self, areas: &[Rect; 2], range: Range) -> bool {
        let is_in =
            |side: usize| self.changed[side].iter().any(|other| order(range, &areas[side], other) == 0);
        is_in(0) || is_in(1)
    }

    /// Whether it goes along with a line that a change `pushed`, or something else in its row moved, as a
    /// frame that went to another word.
    fn is_pushed_across(&self, part: &Part, pushed: &[f32]) -> bool {
        pushed.iter().any(|across| (across - part.by[0]).abs() <= SAME_WAY)
            || self.things.iter().any(|Thing { by, areas, .. }| {
                far(*by) >= ROUNDING
                    && !alike(*by, part.by, SAME_WAY)
                    && (0..2).any(|side| order(DOWN, &part.areas[side], &areas[side]) == 0)
            })
    }

    /// Whether its first word stands in a column with something that changed, as numbers do that end at one
    /// place: a wider one pushes all of them.
    fn is_in_column(&self, part: &Part) -> bool {
        (0..2).any(|side| {
            let own = &part.first[side];
            self.changed[side].iter().any(|other| {
                let is_one = |a: f32, b: f32| (a - b).abs() <= IN_COLUMN;
                is_one(own.right, other.right) || is_one(own.middle().x, other.middle().x)
            })
        })
    }
}

/// The words of each line that moved alike, one behind the other.
fn in_lines(
    (before, i): (&Side<'_>, usize),
    (after, j): (&Side<'_>, usize),
    partner: impl Fn(usize) -> Option<(usize, [f32; 2])>,
    thing: impl Fn(usize) -> Option<Thing>,
) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for line in before.lines.get(&i).into_iter().flatten() {
        let start = parts.len();
        let mut goes_on = false;
        for item in line {
            let Some(Thing { key, by, areas, letters }) = thing(*item) else {
                goes_on = false;
                continue;
            };
            match parts.last_mut().filter(|part| goes_on && alike(part.by, by, SAME_WAY)) {
                Some(part) => {
                    part.items.push(*item);
                    part.keys.push(key);
                    part.areas = [0, 1].map(|side| part.areas[side].union(&areas[side]));
                    part.letters += letters;
                }
                None => {
                    parts.push(Part {
                        items: vec![*item],
                        keys: vec![key],
                        by,
                        areas,
                        first: areas,
                        letters,
                        is_line: false,
                        around: None,
                    });
                }
            }
            goes_on = true;
        }
        if let [part] = &mut parts[start..] {
            let first = partner(line[0]).map(|(first, _)| first);
            let mut lines = after.lines.get(&j).into_iter().flatten();
            let is_whole = lines.any(|other| Some(other[0]) == first && other.len() == line.len());
            part.is_line = is_whole && part.items.len() == line.len();
        }
    }
    parts
}

/// -1 if the first one comes first, 1 if it comes last, 0 if they share half of the smaller one.
pub fn order(range: Range, a: &Rect, b: &Rect) -> i8 {
    let (a, b) = (range(a), range(b));
    let shared = a[1].min(b[1]) - a[0].max(b[0]);
    let smaller = (a[1] - a[0]).min(b[1] - b[0]);
    if shared >= 0.5 * smaller {
        0
    } else if a[0] + a[1] < b[0] + b[1] {
        -1
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAYS: [f32; 2] = [0.0, 0.0];

    /// Things on a page; each is known by the place at which it was put in.
    struct Sheet(Page);

    impl Sheet {
        fn new() -> Self {
            let (blocks, changed) = Default::default();
            Self(Page { parts: Vec::new(), things: Vec::new(), blocks, changed, limit: 10.0 })
        }

        fn part(mut self, look: u32, letters: usize, area: [f32; 4], by: [f32; 2]) -> Self {
            let [left, top, right, bottom] = area;
            let new = Rect::new(left + by[0], top + by[1], right + by[0], bottom + by[1]);
            let areas = [Rect::new(left, top, right, bottom), new];
            self.0.blocks.add(self.0.parts.len(), areas);
            self.0.parts.push(Part {
                items: vec![self.0.parts.len()],
                keys: vec![look],
                by,
                areas,
                first: areas,
                letters,
                is_line: letters > 0,
                around: None,
            });
            self.0.things.push(Thing { key: look, by, areas, letters });
            self
        }

        /// A line of ten letters, 10 pt high.
        fn line(self, look: u32, [left, top]: [f32; 2], by: [f32; 2]) -> Self {
            self.part(look, 10, [left, top, left + 50.0, top + 10.0], by)
        }

        fn drawing(self, look: u32, area: [f32; 4], by: [f32; 2]) -> Self {
            self.part(look, 0, area, by)
        }

        fn changed(mut self, [left, top, right, bottom]: [f32; 4]) -> Self {
            self.0.changed.iter_mut().for_each(|side| side.push(Rect::new(left, top, right, bottom)));
            self
        }

        fn misplaced(&self) -> Vec<usize> {
            self.0.misplaced()
        }
    }

    #[test]
    fn only_things_that_look_different_change_places() {
        let swapped = |looks: [u32; 2]| {
            let sheet = Sheet::new().line(looks[0], [0.0, 0.0], [0.0, 9.0]);
            sheet.line(looks[1], [0.0, 9.0], [0.0, -9.0]).misplaced()
        };
        assert_eq!(swapped([1, 2]), [0, 1]);
        assert!(swapped([1, 1]).is_empty());
    }

    #[test]
    fn who_makes_a_little_room_did_not_change_places() {
        let sheet = Sheet::new().line(1, [0.0, 0.0], [0.0, 1.0]);
        assert_eq!(sheet.drawing(2, [0.0, 10.0, 50.0, 11.0], [0.0, -9.9]).misplaced(), [1]);
    }

    #[test]
    fn what_stands_neither_beside_nor_above_was_not_passed() {
        let passes = |left: f32| {
            let sheet = Sheet::new().drawing(1, [0.0, 0.0, 5.0, 5.0], [0.0, 9.0]);
            sheet.line(2, [left, 5.0], [0.0, -5.0]).misplaced().contains(&0)
        };
        assert!(passes(0.0));
        assert!(!passes(60.0));
    }

    /// As when a matrix is transposed.
    #[test]
    fn letters_that_swap_over_a_corner_change_places() {
        let sheet = Sheet::new().part(1, 1, [7.0, 0.0, 11.0, 5.0], [-7.0, 6.0]);
        assert_eq!(sheet.part(2, 1, [0.0, 6.0, 4.0, 11.0], [7.0, -6.0]).misplaced(), [0, 1]);
    }

    /// The second line starts at another place, the third one stays.
    fn indented(from: f32, by: f32) -> Sheet {
        Sheet::new().line(1, [from, 20.0], [by, 0.0]).line(2, [0.0, 32.0], STAYS)
    }

    #[test]
    fn a_line_that_starts_like_its_neighbour_on_one_side_has_another_indent() {
        assert_eq!(indented(0.0, 8.0).misplaced(), [0]);
        assert_eq!(indented(8.0, -8.0).misplaced(), [0]);
        assert!(indented(4.0, 8.0).misplaced().is_empty());
    }

    #[test]
    fn code_on_a_slide_starts_flush_but_a_narrow_space_is_an_indent() {
        assert_eq!(indented(0.74, 6.0).misplaced(), [0]);
        assert_eq!(indented(0.0, 1.25).misplaced(), [0]);
        assert!(indented(1.25, 6.0).misplaced().is_empty());
    }

    #[test]
    fn a_line_behind_an_empty_one_tells_the_indent_too() {
        let from = |top: f32| Sheet::new().line(1, [0.0, 0.0], [8.0, 0.0]).line(2, [0.0, top], STAYS);
        assert_eq!(from(34.0).misplaced(), [0]);
        assert!(from(36.0).misplaced().is_empty());
    }

    /// A line nearer than the one below, in a column to the left or right.
    #[test]
    fn a_line_of_another_column_does_not_tell_the_indent() {
        for beside in [-80.0, 80.0] {
            for top in [12.0, 28.0] {
                assert_eq!(indented(0.0, 8.0).line(3, [beside, top], STAYS).misplaced(), [0]);
                assert_eq!(indented(8.0, -8.0).line(3, [beside, top], STAYS).misplaced(), [0]);
            }
        }
    }

    /// The nearest line of its own column starts elsewhere, before and after.
    #[test]
    fn only_the_next_line_of_the_column_tells_the_indent() {
        assert!(indented(0.0, 8.0).line(3, [20.0, 31.0], STAYS).misplaced().is_empty());
    }

    /// They share width only before or only after the move.
    #[test]
    fn a_short_line_that_comes_over_the_next_one_or_leaves_it_has_another_indent() {
        for (from, by) in [(0.0, 8.0), (8.0, -8.0)] {
            let sheet = Sheet::new().part(1, 1, [from, 20.0, from + 5.0, 30.0], [by, 0.0]);
            assert_eq!(sheet.line(2, [8.0, 32.0], STAYS).misplaced(), [0]);
        }
    }

    #[test]
    fn a_line_that_goes_along_with_a_pushed_one_keeps_its_indent() {
        let pushed = |by: f32| {
            let sheet = indented(0.0, 8.0).line(3, [0.0, 0.0], [by, 0.0]);
            sheet.changed([70.0, 0.0, 90.0, 10.0]).misplaced().contains(&0)
        };
        assert!(pushed(4.0));
        assert!(!pushed(8.0));
    }

    #[test]
    fn a_line_beside_something_that_moved_otherwise_keeps_its_indent() {
        let beside = |by: [f32; 2]| indented(0.0, 8.0).line(3, [100.0, 20.0], by).misplaced().contains(&0);
        assert!(beside(STAYS));
        assert!(!beside([-4.0, 0.0]));
    }

    #[test]
    fn a_part_of_a_line_has_no_indent() {
        let mut sheet = indented(0.0, 8.0);
        sheet.0.parts[0].is_line = false;
        assert!(sheet.misplaced().is_empty());
    }

    /// Something of so many letters goes from the row of one word to the next. Both words move by `down`.
    fn ticked(letters: usize, down: f32) -> Sheet {
        let word = |sheet: Sheet, look, top: f32| {
            sheet.part(look, 5, [20.0, top - down, 45.0, top + 10.0 - down], [0.0, down])
        };
        let sheet = Sheet::new().part(1, letters, [0.0, 0.0, 6.0, 10.0], [0.0, 9.5]);
        word(word(sheet, 2, down), 3, 9.5)
    }

    #[test]
    fn a_tick_that_goes_to_another_word_has_another_row() {
        assert_eq!(ticked(1, 0.0).misplaced(), [0]);
        assert_eq!(ticked(0, 0.0).misplaced(), [0]);
    }

    #[test]
    fn a_column_that_moves_as_a_whole_has_no_other_rows() {
        let with =
            |by: [f32; 2]| ticked(1, 0.0).part(1, 1, [0.0, 19.0, 6.0, 29.0], by).misplaced().contains(&0);
        assert!(with(STAYS));
        assert!(!with([0.0, 9.5]));
    }

    #[test]
    fn a_tick_beside_a_change_is_only_pushed() {
        assert!(ticked(1, 0.0).changed([100.0, 0.0, 150.0, 10.0]).misplaced().is_empty());
    }

    #[test]
    fn words_that_went_far_do_not_tell_the_row() {
        assert!(ticked(1, 20.0).misplaced().is_empty());
    }

    #[test]
    fn a_long_line_past_short_labels_has_no_other_row() {
        assert!(ticked(12, 0.0).misplaced().is_empty());
    }

    #[test]
    fn a_figure_that_went_far_says_nothing_of_a_place_in_it() {
        let moves = |down: f32| {
            let sheet = Sheet::new().drawing(1, [40.0, 40.0, 45.0, 45.0], [3.0, 0.0]);
            sheet.drawing(2, [0.0, 0.0, 100.0, 100.0], [0.0, down]).misplaced().contains(&0)
        };
        assert!(moves(0.0));
        assert!(!moves(20.0));
    }

    /// A line that goes with the words of one node is still what another one passed.
    #[test]
    fn a_word_passes_a_line_that_goes_with_other_words() {
        let passes = |top: f32| {
            let mut sheet = Sheet::new().part(1, 1, [0.0, 0.0, 5.0, 8.0], [0.0, 9.0]);
            let areas = [Rect::new(0.0, top, 90.0, top + 0.4); 2];
            sheet.0.things.push(Thing { key: 2, by: STAYS, areas, letters: 0 });
            sheet.misplaced().contains(&0)
        };
        assert!(passes(8.3));
        assert!(!passes(20.0));
    }

    /// A frame that goes 8 pt to the right, and two words that make a little room.
    #[test]
    fn a_frame_around_another_word_has_another_place() {
        let framed = |first: f32, second: f32, [frame, words]: [f32; 2]| {
            let sheet = Sheet::new().drawing(1, [0.0, 0.0, 8.0, 10.0], [frame, 0.0]);
            let sheet = sheet.part(2, 1, [first, 2.0, first + 4.0, 8.0], [words, 0.0]);
            let sheet = sheet.part(3, 1, [second, 2.0, second + 4.0, 8.0], [words, 0.0]);
            sheet.misplaced().contains(&0)
        };
        assert!(framed(2.0, 11.0, [8.0, -1.0]));
        assert!(!framed(2.0, 30.0, [8.0, -1.0]));
        assert!(!framed(-20.0, 11.0, [8.0, -1.0]));
        // Here the words went on and the frame hardly moved.
        assert!(!framed(2.0, 11.0, [0.6, -8.4]));
    }

    /// An arrow in a frame that stays, 6 pt higher than before, beside a block.
    #[test]
    fn a_drawing_goes_along_with_what_is_pushed_or_went_far() {
        let marked_at = |left: f32, by: [f32; 2], is_changed: bool| {
            let sheet = Sheet::new().drawing(1, [10.0, 50.0, 30.0, 53.0], [0.0, -6.0]);
            let sheet = sheet.drawing(2, [0.0, 0.0, 100.0, 100.0], STAYS);
            let sheet = sheet.drawing(3, [left, 45.0, 90.0, 58.0], by);
            let sheet = if is_changed { sheet.changed([left, 58.0, 90.0, 70.0]) } else { sheet };
            sheet.misplaced().contains(&0)
        };
        let marked = |by, is_changed| marked_at(32.0, by, is_changed);
        assert!(marked([0.0, -6.0], false));
        assert!(!marked([0.0, -6.0], true));
        assert!(marked(STAYS, true));
        assert!(!marked([0.0, 20.0], false));
        assert!(marked_at(50.0, [0.0, -6.0], true));
    }
}
