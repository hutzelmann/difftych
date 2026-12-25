//! The order in which the words of a page are read, from their places: words make lines, lines one
//! below the other a text. It is only a hint for which words belong together.

use std::collections::BTreeMap;

use difftych_model::{Point, Word};

/// A wider gap divides a line, in em.
const GAP: f32 = 1.2;
/// So far apart may baselines be in one line, in em.
const LEVEL: f32 = 0.2;
/// The next line of a text is at least and at most so far below, in em.
const BELOW: [f32; 2] = [0.4, 2.2];

/// A word in its text: the words before and behind it, and whether it starts a line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Place {
    pub previous: Option<usize>,
    pub next: Option<usize>,
    pub starts_line: bool,
}

/// Where the text of a word runs, as a vector of length 1.
pub fn direction(word: &Word) -> Point {
    let (x, y) = (word.end.x - word.origin.x, word.end.y - word.origin.y);
    let length = x.hypot(y);
    if length > 0.01 * word.size { Point::new(x / length, y / length) } else { Point::new(1.0, 0.0) }
}

/// A word in coordinates that run with the text: along the line and down.
#[derive(Clone, Copy)]
struct Along {
    index: usize,
    from: f32,
    to: f32,
    down: f32,
    size: f32,
}

struct Line {
    words: Vec<Along>,
}

impl Line {
    fn from(&self) -> f32 {
        self.words[0].from
    }

    fn to(&self) -> f32 {
        self.words[self.words.len() - 1].to
    }

    fn down(&self) -> f32 {
        self.words[0].down
    }

    fn size(&self) -> f32 {
        self.words.iter().map(|word| word.size).fold(0.0, f32::max)
    }
}

/// Words from left to right, as indices.
pub type Words = Vec<usize>;

/// The words of a page in their order.
pub struct Order {
    /// The place of each word, in the order of the words given.
    pub places: Vec<Place>,
    /// All words at one height, from top to bottom: a row of a table, or lines side by side.
    pub rows: Vec<Words>,
    /// The same, but divided where a gap is wide.
    pub lines: Vec<Words>,
}

pub fn order(words: &[&Word]) -> Order {
    let mut directions: BTreeMap<(i32, i32), Vec<Along>> = BTreeMap::new();
    for (index, word) in words.iter().enumerate() {
        let way = direction(word);
        let along = |point: Point| point.x * way.x + point.y * way.y;
        let down = word.origin.y * way.x - word.origin.x * way.y;
        let key = ((way.x * 50.0).round() as i32, (way.y * 50.0).round() as i32);
        let placed = Along { index, from: along(word.origin), to: along(word.end), down, size: word.size };
        directions.entry(key).or_default().push(placed);
    }
    let mut places = vec![Place::default(); words.len()];
    let indices = |words: &[Along]| words.iter().map(|word| word.index).collect::<Words>();
    let (mut all_rows, mut all_lines) = (Vec::new(), Vec::new());
    for words in directions.into_values() {
        let rows = rows(words);
        all_rows.extend(rows.iter().map(|row| indices(row)));
        let lines = lines(rows);
        all_lines.extend(lines.iter().map(|line| indices(&line.words)));
        let next = next_lines(&lines);
        for (line, next) in lines.iter().zip(next) {
            places[line.words[0].index].starts_line = true;
            for two in line.words.windows(2) {
                join(&mut places, two[0].index, two[1].index);
            }
            if let Some(next) = next {
                join(&mut places, line.words[line.words.len() - 1].index, lines[next].words[0].index);
            }
        }
    }
    Order { places, rows: all_rows, lines: all_lines }
}

fn join(places: &mut [Place], first: usize, second: usize) {
    places[first].next = Some(second);
    places[second].previous = Some(first);
}

/// Words of about the same height, from top to bottom.
fn rows(mut words: Vec<Along>) -> Vec<Vec<Along>> {
    words.sort_by(|a, b| a.down.total_cmp(&b.down).then(a.from.total_cmp(&b.from)));
    let mut rows: Vec<Vec<Along>> = Vec::new();
    for word in words {
        // Columns side by side may have baselines that differ a little, so rows overlap.
        let near = |row: &&mut Vec<Along>| {
            let first = row[0];
            (word.down - first.down).abs() <= LEVEL * word.size.min(first.size)
        };
        match rows.iter_mut().rev().take(4).find(near) {
            Some(row) => row.push(word),
            None => rows.push(vec![word]),
        }
    }
    rows.iter_mut().for_each(|row| row.sort_by(|a, b| a.from.total_cmp(&b.from)));
    rows
}

/// Lines from top to bottom: rows, those with a wide gap as two.
fn lines(rows: Vec<Vec<Along>>) -> Vec<Line> {
    let mut lines = Vec::new();
    for row in rows {
        let mut line: Vec<Along> = Vec::new();
        for word in row {
            if let Some(last) =
                line.last().filter(|last| word.from - last.to > GAP * word.size.max(last.size))
            {
                let _ = last;
                lines.push(Line { words: std::mem::take(&mut line) });
            }
            line.push(word);
        }
        lines.push(Line { words: line });
    }
    lines.sort_by(|a, b| a.down().total_cmp(&b.down()).then(a.from().total_cmp(&b.from())));
    lines
}

/// For each line the one that goes on below it.
fn next_lines(lines: &[Line]) -> Vec<Option<usize>> {
    let mut taken = vec![false; lines.len()];
    let mut next = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let size = line.size();
        let mut best: Option<(usize, f32, f32)> = None;
        for (j, below) in lines.iter().enumerate().skip(i + 1) {
            let far = below.down() - line.down();
            if far > BELOW[1] * size {
                break;
            }
            let common = line.to().min(below.to()) - line.from().max(below.from());
            if far < BELOW[0] * size || common <= 0.0 || taken[j] {
                continue;
            }
            // The nearest one; of those side by side the one that lies more below this line.
            let better = best.is_none_or(|(_, down, overlap)| {
                far < down - LEVEL * size || far <= down + LEVEL * size && common > overlap
            });
            if better {
                best = Some((j, far, common));
            }
        }
        if let Some((j, ..)) = best {
            taken[j] = true;
        }
        next.push(best.map(|(j, ..)| j));
    }
    next
}

#[cfg(test)]
mod tests {
    use super::order;
    use difftych_model::{Point, Rect, Word};

    fn word(x: f32, y: f32) -> Word {
        let (origin, end) = (Point::new(x, y), Point::new(x + 20.0, y));
        let ink = Rect::new(x, y - 7.0, x + 20.0, y);
        Word { text: "word".into(), elements: vec![], origin, end, size: 10.0, ink, hidden: false }
    }

    #[test]
    fn two_columns_are_read_one_after_the_other() {
        // Drawn row by row: left 0, right 1, left 2 and 3 in one line, right 4.
        let words =
            [word(10.0, 20.0), word(150.0, 21.0), word(10.0, 32.0), word(33.0, 32.0), word(150.0, 33.0)];
        let places = order(&words.iter().collect::<Vec<_>>()).places;
        let next: Vec<_> = places.iter().map(|place| place.next).collect();
        assert_eq!(next, [Some(2), Some(4), Some(3), None, None]);
        assert_eq!(places.iter().filter(|place| place.starts_line).count(), 4);
    }

    #[test]
    fn a_paragraph_far_below_is_another_text() {
        let words = [word(10.0, 20.0), word(10.0, 60.0)];
        assert_eq!(order(&words.iter().collect::<Vec<_>>()).places[0].next, None);
    }
}
