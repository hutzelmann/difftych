//! The order in which the words of a page are read, from their places: words make lines, lines one
//! below the other a text. It is only a hint for which words belong together.

use std::collections::BTreeMap;

use difftych_model::{Point, Rect, Word};

use super::items::Side;

/// A wider gap divides a line, in em.
const GAP: f32 = 1.2;
/// A narrower gap divides columns of text too, if it goes through so many rows with so many words right
/// beside it on each side. The space between two words is at most half an em in most lines, and not at one
/// place in all.
const GUTTER: f32 = 0.7;
const ROWS: usize = 4;
const TEXT: usize = 4;
/// Words whose ways, so many times as long, round to the same whole numbers run the same way.
const DIRECTIONS: f32 = 50.0;
/// So many of the latest rows are asked whether a word is level with them.
const LATEST: usize = 4;
/// So far apart may baselines be in one line, in em.
const LEVEL: f32 = 0.2;
/// The next line of a text is at least and at most so far below, in em.
const BELOW: [f32; 2] = [0.4, 2.2];
/// A bullet stands beside words when its middle is no higher above their baseline than this, and it is
/// no further before them, in em of these words.
const HEIGHT: f32 = 0.7;
const BEFORE: f32 = 3.0;
/// A bullet has no more signs than this.
const SIGNS: usize = 2;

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
    /// How far down the middle of what it draws is.
    middle: f32,
    size: f32,
    /// Whether it has neither letters nor digits, as a bullet.
    is_sign: bool,
}

impl Along {
    /// A word where the text runs along `way`.
    fn new(index: usize, word: &Word, way: Point) -> Self {
        let along = |point: Point| point.x * way.x + point.y * way.y;
        let across = |point: Point| point.y * way.x - point.x * way.y;
        Self {
            index,
            from: along(word.origin),
            to: along(word.end),
            down: across(word.origin),
            middle: across(word.ink.middle()),
            size: word.size,
            is_sign: word.text.chars().count() <= SIGNS && !word.text.contains(char::is_alphanumeric),
        }
    }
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
        let key = ((way.x * DIRECTIONS).round() as i32, (way.y * DIRECTIONS).round() as i32);
        directions.entry(key).or_default().push(Along::new(index, word, way));
    }
    let mut places = vec![Place::default(); words.len()];
    let (mut all_rows, mut all_lines) = (Vec::new(), Vec::new());
    for words in directions.into_values() {
        let rows = rows(words);
        all_rows.extend(rows.iter().map(|row| indices(row)));
        let lines = lines(&rows);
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

/// The rows of the words of a page whose middle lies in a box, from top to bottom, as items. A row of a
/// table is level, whichever way the words in its cells run.
pub fn rows_in(side: &Side<'_>, page: usize, area: &Rect) -> Vec<Words> {
    let is_in = |i: &usize| side.items[*i].is_word() && side.items[*i].is_in(area);
    level_rows(side.on(page).filter(is_in).filter_map(|i| Some((i, side.word(i)?))))
}

/// The rows of words with their numbers, from top to bottom, whichever way the words run.
pub fn level_rows<'w>(words: impl Iterator<Item = (usize, &'w Word)>) -> Vec<Words> {
    let place = |(i, word)| Along::new(i, word, Point::new(1.0, 0.0));
    rows(words.map(place).collect()).iter().map(|row| indices(row)).collect()
}

fn indices(words: &[Along]) -> Words {
    words.iter().map(|word| word.index).collect()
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
        match rows.iter_mut().rev().take(LATEST).find(near) {
            Some(row) => row.push(word),
            None => rows.push(vec![word]),
        }
    }
    join_bullets(&mut rows);
    rows.iter_mut().for_each(|row| row.sort_by(|a, b| a.from.total_cmp(&b.from)));
    rows
}

/// Puts bullets into the row of the words behind them. One that is much smaller or larger than these
/// words has another baseline.
fn join_bullets(rows: &mut Vec<Vec<Along>>) {
    let is_bullets = |row: &[Along]| row.iter().all(|word| word.is_sign);
    let largest = rows.iter().flatten().map(|word| word.size).fold(0.0, f32::max);
    let beside = |bullet: &Along| {
        let slack = LEVEL * largest;
        let first = rows.partition_point(|row| row[0].down < bullet.middle - slack);
        let last = rows.partition_point(|row| row[0].down <= bullet.middle + HEIGHT * largest + slack);
        let near = (first..last).filter(|row| !is_bullets(&rows[*row]));
        let words = near.flat_map(|row| rows[row].iter().map(move |word| (row, word)));
        let gap = |word: &Along| word.from - bullet.to;
        let fits = |(_, word): &(usize, &Along)| {
            (0.0..=HEIGHT * word.size).contains(&(word.down - bullet.middle))
                && (0.0..=BEFORE * word.size).contains(&gap(word))
        };
        let nearest = words.filter(fits).min_by(|(_, a), (_, b)| gap(a).total_cmp(&gap(b)));
        nearest.map(|(row, word)| (row, Along { down: word.down, ..*bullet }))
    };
    // Signs in one row of which some stand alone are no bullets.
    let bullets = rows.iter().enumerate().filter(|(_, row)| is_bullets(row));
    let found: Vec<(usize, Vec<(usize, Along)>)> = bullets
        .filter_map(|(n, row)| Some((n, row.iter().map(beside).collect::<Option<Vec<_>>>()?)))
        .collect();
    for (n, bullets) in found {
        rows[n].clear();
        bullets.into_iter().for_each(|(row, bullet)| rows[row].push(bullet));
    }
    rows.retain(|row| !row.is_empty());
}

/// The gap between two words of a row in em.
fn gap(last: &Along, next: &Along) -> f32 {
    (next.from - last.to) / next.size.max(last.size)
}

/// Whether enough words stand beside a strip, without another gap as wide between them: more than the number
/// of a heading or a cell.
fn is_text<'a>(words: impl Iterator<Item = &'a Along> + Clone) -> bool {
    let room = |(a, b): (&Along, &Along)| gap(a, b).max(gap(b, a));
    let pairs = words.clone().zip(words.clone().skip(1)).take(TEXT - 1);
    words.take(TEXT).count() == TEXT && pairs.map(room).all(|gap| gap < GUTTER)
}

/// Whether the gap before word `at` of a row is one between two columns of text: a strip that stays free
/// in the rows above and below.
fn is_gutter(rows: &[Vec<Along>], row: usize, at: usize) -> bool {
    let (last, next) = (rows[row][at - 1], rows[row][at]);
    let least = GUTTER * next.size.max(last.size);
    let mut strip = [last.to, next.from];
    let mut found = 0;
    // Nearest first above, then below. `false` where the strip or the text ends.
    let mut look = |row: &[Along], beside: f32| {
        if (row[0].down - beside).abs() > BELOW[1] * last.size.max(next.size) {
            return false;
        }
        let middle = f32::midpoint(strip[0], strip[1]);
        let cut = row.partition_point(|word| f32::midpoint(word.from, word.to) < middle);
        let (left, right) = row.split_at(cut);
        let free = [
            left.iter().map(|word| word.to).fold(strip[0], f32::max),
            right.iter().map(|word| word.from).fold(strip[1], f32::min),
        ];
        if free[1] - free[0] < least {
            return false;
        }
        strip = free;
        found += usize::from(is_text(left.iter().rev()) && is_text(right.iter()));
        found < ROWS
    };
    let mut beside = last.down;
    for row in rows[..=row].iter().rev() {
        if !look(row, beside) {
            break;
        }
        beside = row[0].down;
    }
    beside = last.down;
    for row in &rows[row + 1..] {
        if !look(row, beside) {
            break;
        }
        beside = row[0].down;
    }
    found >= ROWS
}

/// Lines from top to bottom: rows, those with a wide gap or over two columns as two.
fn lines(rows: &[Vec<Along>]) -> Vec<Line> {
    let mut lines = Vec::new();
    for (n, row) in rows.iter().enumerate() {
        let mut line: Vec<Along> = Vec::new();
        for (at, word) in row.iter().copied().enumerate() {
            let is_end = |last: &Along| {
                let gap = gap(last, &word);
                gap > GAP || gap >= GUTTER && is_gutter(rows, n, at)
            };
            if line.last().is_some_and(is_end) {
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

    /// A dot whose middle is 3 pt above a line at `y`, in type of any size.
    fn dot(x: f32, y: f32, size: f32) -> Word {
        let (origin, end) =
            (Point::new(x, y - 3.0 + 0.4 * size), Point::new(x + 0.4 * size, y - 3.0 + 0.4 * size));
        let ink = Rect::new(x, y - 3.0 - 0.2 * size, x + 0.4 * size, y - 3.0 + 0.2 * size);
        Word { text: "●".into(), elements: vec![], origin, end, size, ink, hidden: false }
    }

    fn rows(words: &[Word]) -> Vec<Vec<usize>> {
        order(&words.iter().collect::<Vec<_>>()).rows
    }

    #[test]
    fn a_bullet_of_any_size_stands_in_the_row_of_its_words() {
        for size in [3.0, 4.5, 7.5, 10.0] {
            // Two columns; the words of the right one stand 3 pt lower.
            let words = [
                dot(10.0, 20.0, size),
                word(30.0, 20.0),
                dot(110.0, 23.0, size),
                word(130.0, 23.0),
                dot(10.0, 32.0, size),
                word(30.0, 32.0),
            ];
            assert_eq!(rows(&words), [vec![0, 1], vec![2, 3], vec![4, 5]], "{size}");
        }
        for size in [16.0, 24.0] {
            let words = [dot(10.0, 20.0, size), word(30.0, 20.0), dot(10.0, 40.0, size), word(30.0, 40.0)];
            assert_eq!(rows(&words), [vec![0, 1], vec![2, 3]], "{size}");
        }
    }

    #[test]
    fn a_dot_without_words_behind_it_keeps_its_own_row() {
        // Too far before the word, behind it, and between two lines.
        for alone in [dot(10.0, 20.0, 4.5), dot(80.0, 20.0, 4.5), dot(40.0, 25.0, 4.5)] {
            assert_eq!(rows(&[alone, word(50.0, 20.0)]).len(), 2);
        }
    }

    /// How many lines rows make whose words stand at the given places, each 20 pt wide.
    fn lines(rows: usize, across: &[f32]) -> usize {
        let words: Vec<Word> = (0..rows)
            .flat_map(|row| across.iter().map(move |x| word(*x, 20.0 + 12.0 * row as f32)))
            .collect();
        order(&words.iter().collect::<Vec<_>>()).lines.len()
    }

    #[test]
    fn a_narrow_gap_between_two_texts_divides_the_rows() {
        // Eight words in a row with 3 pt between them, and 9 pt in the middle.
        let text = [0.0, 23.0, 46.0, 69.0, 98.0, 121.0, 144.0, 167.0];
        assert_eq!(lines(4, &text), 8);
        // Too few rows, or too few words on one side, as the number before a heading or a cell.
        assert_eq!(lines(3, &text), 3);
        assert_eq!(lines(6, &text[1..]), 6);
        // Cells with such a gap between all of them.
        assert_eq!(lines(6, &[0.0, 29.0, 58.0, 87.0, 116.0, 145.0, 174.0, 203.0]), 6);
    }
}
