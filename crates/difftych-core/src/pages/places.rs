//! Where the drawings of a page stand. It tells apart pages that hold the same things, such as the
//! steps of a slide on which a highlight goes from one box to the next.

use std::collections::HashMap;

use difftych_model::{Point, Rect, Word};

/// Drawings within this many pt are at one place. Rounding moves them by much less, a step of a
/// slide by more.
const NEAR: f32 = 1.0;
/// Side of the cells in which places are looked up, in pt. Most places are in one cell with all that
/// is near them.
const CELL: f32 = 8.0;
/// So many words above a drawing, and so many below, tell where it stands: the nearest ones, and the
/// nearest of those that stand only once on the page. The cells of a table may be the same in each
/// row, and a word that stood once may be repeated in new text; so neither is enough alone.
const WORDS: usize = 2;
/// How often the places of one drawing count: once on the page and once for each word. The words say
/// more: when text above pushes a table down by one row, the marker of each row gets to the place on
/// the page where that of the next row was, but it stays beside its words.
pub const PER_DRAWING: u32 = 1 + 4 * WORDS as u32;

/// A drawing, by its number, and the word it is measured from; without one it is the page.
type Kind = (u32, Option<u32>);
/// A square with the side [`CELL`], counted from the upper left.
type Cell = [i32; 2];

/// Gives each drawing at each place a number, for both documents.
#[derive(Default)]
pub struct Places {
    /// The known places of each kind with their numbers.
    cells: HashMap<(Kind, Cell), Vec<(Point, u32)>>,
    count: u32,
}

impl Places {
    /// The numbers of a drawing on the page and beside the words around it.
    /// Those beside words stay when text above pushes all down, and new text takes only some of them.
    pub fn numbers(&mut self, drawing: u32, area: &Rect, words: &Beside) -> [u32; PER_DRAWING as usize] {
        let at = middle(area);
        let on_page = self.number((drawing, None), at);
        let mut found = [on_page; PER_DRAWING as usize];
        let mut places = found[1..].iter_mut();
        for [above, below] in words.nearest(area) {
            for (side, other) in [(&above, &below), (&below, &above)] {
                let side = if side.is_empty() { other } else { side };
                // A drawing counts as much beside few words as beside many.
                for (place, (word, origin)) in places.by_ref().take(WORDS).zip(side.iter().cycle()) {
                    let from_word = Point::new(at.x - origin.x, at.y - origin.y);
                    *place = self.number((drawing, Some(*word)), from_word);
                }
            }
        }
        found
    }

    fn number(&mut self, kind: Kind, at: Point) -> u32 {
        let cell = |place: f32| (place / CELL).floor() as i32;
        let cells = |place: f32| cell(place - NEAR)..=cell(place + NEAR);
        let around = cells(at.x).flat_map(|x| cells(at.y).map(move |y| [x, y]));
        let known = around.filter_map(|cell| self.cells.get(&(kind, cell))).flatten();
        let far = |place: &Point| (place.x - at.x).abs().max((place.y - at.y).abs());
        let nearest = known.min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)).then(a.1.cmp(&b.1)));
        if let Some((_, number)) = nearest.filter(|(place, _)| far(place) <= NEAR) {
            return *number;
        }
        let number = self.count;
        self.count += 1;
        self.cells.entry((kind, [cell(at.x), cell(at.y)])).or_default().push((at, number));
        number
    }
}

/// Words with their numbers, from top to bottom.
type Lines = Vec<(u32, Point)>;

/// The words of a page.
pub struct Beside {
    all: Lines,
    /// Those that stand only once on the page.
    single: Lines,
}

impl Beside {
    pub fn new<'a>(words: impl Iterator<Item = (u32, &'a Word)>) -> Self {
        Self::from_lines(words.map(|(number, word)| (number, word.origin)).collect())
    }

    fn from_lines(mut all: Lines) -> Self {
        all.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
        let mut counts: HashMap<u32, u32> = HashMap::new();
        all.iter().for_each(|(word, _)| *counts.entry(*word).or_default() += 1);
        let mut single: Lines = all.iter().filter(|(word, _)| counts[word] == 1).copied().collect();
        if single.is_empty() {
            single.clone_from(&all);
        }
        Self { all, single }
    }

    /// The words that start nearest to a drawing, those above its middle and those below; of those
    /// inside it, the ones nearest to its middle. First of all words, then of the single ones.
    fn nearest(&self, area: &Rect) -> [[Lines; 2]; 2] {
        [&self.all, &self.single].map(|words| {
            let below = words.partition_point(|(_, origin)| origin.y < middle(area).y);
            [nearest(words[..below].iter().rev(), area), nearest(words[below..].iter(), area)]
        })
    }
}

/// The nearest of the words, which go further and further up or down.
fn nearest<'a>(words: impl Iterator<Item = &'a (u32, Point)>, area: &Rect) -> Lines {
    let middle = middle(area);
    let outside = |at: f32, from: f32, to: f32| (from - at).max(at - to).max(0.0);
    let mut best: Vec<([f32; 2], (u32, Point))> = Vec::with_capacity(WORDS + 1);
    for word in words {
        let at = word.1;
        let (x, y) = (outside(at.x, area.left, area.right), outside(at.y, area.top, area.bottom));
        let last = best.get(WORDS - 1).map(|(far, _)| *far);
        // Further up or down none can be nearer.
        if last.is_some_and(|[far, _]| y * y > far) {
            break;
        }
        let far = [x * x + y * y, (at.x - middle.x).powi(2) + (at.y - middle.y).powi(2)];
        if last.is_none_or(|last| far < last) {
            best.insert(best.partition_point(|(other, _)| *other <= far), (far, *word));
            best.truncate(WORDS);
        }
    }
    best.into_iter().map(|(_, word)| word).collect()
}

fn middle(area: &Rect) -> Point {
    Point::new((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::{Beside, Places, WORDS};
    use difftych_model::{Point, Rect};

    fn bar(left: f32, top: f32) -> Rect {
        Rect::new(left, top, left + 20.0, top + 10.0)
    }

    #[test]
    fn rounding_leaves_a_drawing_at_its_place() {
        let (mut places, words) = (Places::default(), Beside::from_lines(Vec::new()));
        // The middle is on the edge between two cells.
        let first = places.numbers(0, &bar(38.0, 43.0), &words);
        assert_eq!(first, places.numbers(0, &bar(37.98, 43.02), &words));
        assert_ne!(first, places.numbers(0, &bar(40.0, 43.0), &words));
        assert_ne!(first, places.numbers(1, &bar(38.0, 43.0), &words), "another drawing");
    }

    fn beside(words: &[(u32, f32, f32)]) -> Beside {
        Beside::from_lines(words.iter().map(|(word, x, y)| (*word, Point::new(*x, *y))).collect())
    }

    /// How many places two drawings share.
    fn shared(one: &[u32], other: &[u32]) -> usize {
        one.iter().filter(|place| other.contains(place)).count()
    }

    #[test]
    fn a_drawing_goes_with_the_words_beside_it() {
        // Four lines, two of them with the same first word.
        let words = |down: f32| {
            let lines = [(7, 20.0), (8, 32.0), (7, 44.0), (9, 56.0)];
            beside(&lines.map(|(word, y)| (word, 45.0, y + down)))
        };
        let mut places = Places::default();
        let mark = places.numbers(0, &bar(20.0, 24.0), &words(0.0));
        // Pushed down by one line, the next mark stands where this one was.
        let same = places.numbers(0, &bar(20.0, 36.0), &words(12.0));
        let next = places.numbers(0, &bar(20.0, 48.0), &words(12.0));
        let before = places.numbers(0, &bar(20.0, 36.0), &words(0.0));
        assert_eq!(shared(&mark, &same), 4 * WORDS);
        assert_ne!(mark[0], same[0]);
        assert_eq!(before[0], same[0]);
        assert_eq!(shared(&before, &next), 4 * WORDS);
        assert!(shared(&before, &same) < 2 * WORDS, "beside other words");
    }

    #[test]
    fn equal_cells_do_not_hide_the_name_of_a_row() {
        // Rows with a name on the left and the same word on the right, where the mark is.
        let words = |down: f32| {
            let rows = (0..5u32).flat_map(|i| {
                let y = 20.0 + 12.0 * i as f32 + down;
                [(i, 40.0, y), (9, 200.0, y)]
            });
            beside(&rows.collect::<Vec<_>>())
        };
        let mut places = Places::default();
        let mark = places.numbers(0, &bar(195.0, 36.0), &words(0.0));
        let same = places.numbers(0, &bar(195.0, 48.0), &words(12.0));
        let other = places.numbers(0, &bar(195.0, 36.0), &words(12.0));
        assert!(shared(&mark, &same) > shared(&mark, &other));
    }

    #[test]
    fn new_words_above_leave_the_words_below() {
        let mut places = Places::default();
        let before = beside(&[(7, 40.0, 20.0), (8, 45.0, 52.0)]);
        let after =
            beside(&[(7, 40.0, 20.0), (1, 40.0, 50.0), (2, 50.0, 50.0), (3, 60.0, 50.0), (8, 45.0, 64.0)]);
        let before = places.numbers(0, &bar(40.0, 45.0), &before);
        let after = places.numbers(0, &bar(40.0, 57.0), &after);
        for below in [1 + WORDS..1 + 2 * WORDS, 1 + 3 * WORDS..1 + 4 * WORDS] {
            assert_eq!(before[below.clone()], after[below]);
        }
        assert!(before[1..=WORDS] != after[1..=WORDS]);
    }

    #[test]
    fn without_words_on_one_side_those_of_the_other_count_for_both() {
        let mut places = Places::default();
        let numbers = places.numbers(0, &bar(40.0, 45.0), &beside(&[(7, 40.0, 20.0)]));
        assert!(numbers[1..].iter().all(|place| *place == numbers[1] && *place != numbers[0]));
    }

    #[test]
    fn the_nearest_words_are_found_in_any_direction() {
        let words: Vec<(u32, Point)> =
            (0..60u32).map(|i| (i, Point::new((i * 37 % 100) as f32, (i / 3 * 7) as f32))).collect();
        let beside = Beside::from_lines(words.clone());
        for i in 0..50u32 {
            let area = bar((i * 29 % 110) as f32 + 0.3, (i * 13 % 160) as f32 + 0.1);
            let far = |word: &(u32, Point)| {
                let inside =
                    Point::new(word.1.x.clamp(area.left, area.right), word.1.y.clamp(area.top, area.bottom));
                (word.1.x - inside.x).powi(2) + (word.1.y - inside.y).powi(2)
            };
            let middle = (area.top + area.bottom) / 2.0;
            let sides = [true, false].map(|above| {
                let side = words.iter().filter(|word| (word.1.y < middle) == above);
                let mut side: Vec<f32> = side.map(far).collect();
                side.sort_by(f32::total_cmp);
                side.truncate(WORDS);
                side
            });
            assert_eq!(
                beside.nearest(&area)[0].each_ref().map(|side| side.iter().map(far).collect::<Vec<_>>()),
                sides
            );
        }
        assert_eq!(Beside::from_lines(Vec::new()).nearest(&bar(1.0, 1.0))[0], [vec![], vec![]]);
    }

    #[test]
    fn a_wide_bar_goes_with_the_line_it_marks() {
        let beside = beside(&[(1, 150.0, 20.0), (3, 150.0, 58.0), (2, 5.0, 60.0), (4, 150.0, 72.0)]);
        let [[_, below], _] = beside.nearest(&Rect::new(0.0, 50.0, 300.0, 62.0));
        assert_eq!(below.iter().map(|word| word.0).collect::<Vec<_>>(), [3, 2]);
    }
}
