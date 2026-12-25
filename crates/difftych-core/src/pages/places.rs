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
    /// The numbers of a drawing on the page and beside the nearest of the words. The second one stays when
    /// text above pushes both down.
    pub fn numbers(&mut self, drawing: u32, area: &Rect, words: &Beside) -> [u32; 2] {
        let at = middle(area);
        let on_page = self.number((drawing, None), at);
        let beside = words.nearest(area).map(|(word, origin)| {
            self.number((drawing, Some(word)), Point::new(at.x - origin.x, at.y - origin.y))
        });
        [on_page, beside.unwrap_or(on_page)]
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

/// The words that stand only once on a page, from top to bottom, each with its number. Others could
/// be mistaken for each other, such as "the" in each line of a list.
pub struct Beside(Vec<(u32, Point)>);

impl Beside {
    pub fn new<'a>(words: impl Iterator<Item = (u32, &'a Word)>) -> Self {
        let mut words: Vec<_> = words.map(|(number, word)| (number, word.origin)).collect();
        words.sort_by_key(|(number, _)| *number);
        let mut words: Vec<_> =
            words.chunk_by(|a, b| a.0 == b.0).filter(|same| same.len() == 1).map(|same| same[0]).collect();
        words.sort_by(|a, b| a.1.y.total_cmp(&b.1.y).then(a.1.x.total_cmp(&b.1.x)));
        Self(words)
    }

    /// The word that starts nearest to a drawing; of those inside it, the one nearest to its middle.
    fn nearest(&self, area: &Rect) -> Option<(u32, Point)> {
        let middle = middle(area);
        let outside = |at: f32, from: f32, to: f32| (from - at).max(at - to).max(0.0);
        let mut best: Option<([f32; 2], (u32, Point))> = None;
        let mut look = |word: &(u32, Point)| {
            let at = word.1;
            let (x, y) = (outside(at.x, area.left, area.right), outside(at.y, area.top, area.bottom));
            // Further up or down none can be nearer.
            if best.is_some_and(|([far, _], _)| y * y > far) {
                return false;
            }
            let far = [x * x + y * y, (at.x - middle.x).powi(2) + (at.y - middle.y).powi(2)];
            if best.is_none_or(|(least, _)| far < least) {
                best = Some((far, *word));
            }
            true
        };
        let below = self.0.partition_point(|(_, origin)| origin.y < middle.y);
        let _ = self.0[below..].iter().all(&mut look);
        let _ = self.0[..below].iter().rev().all(&mut look);
        best.map(|(_, word)| word)
    }
}

fn middle(area: &Rect) -> Point {
    Point::new((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::{Beside, Places};
    use difftych_model::{Point, Rect};

    fn bar(left: f32, top: f32) -> Rect {
        Rect::new(left, top, left + 20.0, top + 10.0)
    }

    #[test]
    fn rounding_leaves_a_drawing_at_its_place() {
        let (mut places, words) = (Places::default(), Beside(Vec::new()));
        // The middle is on the edge between two cells.
        let first = places.numbers(0, &bar(38.0, 43.0), &words);
        assert_eq!(first, places.numbers(0, &bar(37.98, 43.02), &words));
        assert_ne!(first, places.numbers(0, &bar(40.0, 43.0), &words));
        assert_ne!(first, places.numbers(1, &bar(38.0, 43.0), &words), "another drawing");
    }

    #[test]
    fn a_drawing_goes_with_the_word_beside_it() {
        let words = |down: f32| {
            let at = |x, y| Point::new(x, y + down);
            Beside(vec![(7, at(40.0, 20.0)), (8, at(45.0, 52.0)), (9, at(45.0, 90.0))])
        };
        let mut places = Places::default();
        let [page, beside] = places.numbers(0, &bar(40.0, 45.0), &words(0.0));
        let [shifted_page, shifted_beside] = places.numbers(0, &bar(40.0, 57.0), &words(12.0));
        assert_ne!(page, shifted_page);
        assert_eq!(beside, shifted_beside);
        assert_ne!(beside, places.numbers(0, &bar(40.0, 83.0), &words(0.0))[1], "beside another word");
    }

    #[test]
    fn the_nearest_word_is_found_in_any_direction() {
        let words: Vec<(u32, Point)> =
            (0..60u32).map(|i| (i, Point::new((i * 37 % 100) as f32, (i / 3 * 7) as f32))).collect();
        let beside = Beside(words.clone());
        for i in 0..50u32 {
            let area = bar((i * 29 % 110) as f32 + 0.3, (i * 13 % 160) as f32 + 0.1);
            let far = |word: &(u32, Point)| {
                let inside =
                    Point::new(word.1.x.clamp(area.left, area.right), word.1.y.clamp(area.top, area.bottom));
                (word.1.x - inside.x).powi(2) + (word.1.y - inside.y).powi(2)
            };
            let nearest = words.iter().map(far).min_by(f32::total_cmp);
            assert_eq!(beside.nearest(&area).as_ref().map(far), nearest);
        }
        assert_eq!(Beside(Vec::new()).nearest(&bar(1.0, 1.0)), None);
    }

    #[test]
    fn a_wide_bar_goes_with_the_line_it_marks() {
        let beside = Beside(vec![(1, Point::new(150.0, 20.0)), (2, Point::new(5.0, 58.0))]);
        assert_eq!(beside.nearest(&Rect::new(0.0, 50.0, 300.0, 62.0)).map(|word| word.0), Some(2));
    }
}
