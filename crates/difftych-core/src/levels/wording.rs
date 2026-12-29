//! Keeps rows of one wording apart that are not the same row.
//!
//! The rows of a table often differ in a cell or two. When one row is removed and another one added
//! elsewhere, their other cells are the same, but nothing went from one row to the other. What tells
//! a row apart is its rarest word.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::items::Side;
use super::lines::NUMBER;
use super::links::{Link, Links};
use super::partners::CLOSE;
use super::rows::Words;

/// Rows of which one word in so many is the same as in a row beside them are rows of one table or
/// lines of one wording.
const LIKE: usize = 4;
/// A line beside others tells its row apart if its rarest word is at least so rare as that of the row.
const RARE: f32 = 0.5;

/// The rows of both documents and the partners they have so far.
pub struct Wording {
    before: Rows,
    after: Rows,
}

/// The rows of one document, one page after the other.
struct Rows {
    rows: Vec<Row>,
    /// The row of each item. Drawings, headers and footers have none.
    of: Vec<Option<usize>>,
    /// Whether each item says little about its row, since a row beside it has it as well or is of the
    /// same wording.
    common: Vec<bool>,
    /// The words of each line. A row may go over two columns of text, and each of them moves on its own.
    lines: Vec<Rarities>,
    line_of: Vec<Option<usize>>,
}

struct Row {
    words: Rarities,
    /// The rows of the other document in which words of this one have their partners.
    partners: BTreeSet<usize>,
    /// The nearest rows above and below that have partners, and whether they are on the same page.
    beside: [Option<usize>; 2],
    is_own: [bool; 2],
    page: usize,
}

impl Row {
    /// Notes the nearest row with partners in one direction, given with its page.
    fn see(&mut self, way: usize, beside: Option<(usize, usize)>) {
        self.beside[way] = beside.map(|(row, _)| row);
        self.is_own[way] = beside.is_some_and(|(_, page)| page == self.page);
    }
}

impl Wording {
    pub fn new(links: &Links<'_, '_>) -> Self {
        let (old, new) = (links.sides.before, links.sides.after);
        let of = [numbers(old, &old.rows), numbers(new, &new.rows)];
        Self {
            before: Rows::new(old, &of[0], links.before(), &of[1]),
            after: Rows::new(new, &of[1], links.after(), &of[0]),
        }
    }

    /// Whether two words stand in different rows of one wording, so that they are the same by chance.
    pub fn are_apart(&self, links: &Links<'_, '_>, before: usize, after: usize) -> bool {
        let (Some(i), Some(j)) = (self.before.of[before], self.after.of[after]) else { return false };
        if !self.before.common[before] || !self.after.common[after] {
            return false;
        }
        let (old, new) = (&self.before.rows[i], &self.after.rows[j]);
        let items = (&links.sides.before.items[before], &links.sides.after.items[after]);
        // What looks the same in place has no mark, whatever row it belongs to. On a page that is centred
        // from top to bottom all rows go a little up or down when one is added.
        let stayed = items.0.group == items.1.group && links.way(before, after)[1].abs() < CLOSE;
        if stayed || old.partners.contains(&j) || self.is_same_gap(old, new, true) {
            return false;
        }
        // Few pages do not tell how rare a word is, nor which row follows the last one of a page.
        if let Some(belong) = links.belong.filter(|_| old.words.depends(&new.words)) {
            belong.ask_all((old.page, new.page));
        }
        let is_same = self.is_same_gap(old, new, false) || old.words.are_alike(&new.words, 0.0);
        !(is_same || self.are_lines_alike(before, after))
    }

    /// Whether two rows stand beside the same row, so that one may have taken the place of the other.
    /// With `is_own` only rows of their own pages count.
    fn is_same_gap(&self, old: &Row, new: &Row, is_own: bool) -> bool {
        (0..2).any(|way| match (old.beside[way], new.beside[way]) {
            (Some(i), Some(j)) if !is_own || old.is_own[way] && new.is_own[way] => {
                self.before.rows[i].partners.contains(&j)
            }
            (None, None) => !is_own,
            _ => false,
        })
    }

    fn are_lines_alike(&self, before: usize, after: usize) -> bool {
        let line = |rows: &Rows, item: usize| Some((rows.line_of[item]?, rows.of[item]?));
        let lines = (line(&self.before, before), line(&self.after, after));
        let (Some((old, i)), Some((new, j))) = lines else { return false };
        let least = RARE * self.before.rows[i].words.most.max(self.after.rows[j].words.most);
        self.before.lines[old].are_alike(&self.after.lines[new], least)
    }
}

/// The words of a row, each with a number that is the greater the fewer rows have it.
struct Rarities {
    words: Vec<(u32, f32)>,
    most: f32,
}

impl Rarities {
    fn new(side: &Side<'_>, words: &Words, rarity: &HashMap<u32, f32>) -> Self {
        let key = |word: &usize| side.items[*word].key;
        let words: Vec<(u32, f32)> = words.iter().map(|word| (key(word), rarity[&key(word)])).collect();
        Self { most: words.iter().map(|(_, rarity)| *rarity).fold(0.0, f32::max), words }
    }

    /// Whether [`Self::are_alike`] may say something else when more of the document is read, since other
    /// words may be the rarest then. It cannot when one of the two has all words of the other one.
    fn depends(&self, other: &Self) -> bool {
        let lacks = |one: &Self, other: &Self| {
            one.words.iter().any(|(key, _)| other.words.iter().all(|(word, _)| word != key))
        };
        lacks(self, other) && lacks(other, self)
    }

    /// Whether the rarest word of one of the two is in the other one as well.
    fn are_alike(&self, other: &Self, least: f32) -> bool {
        let has = |other: &Self, rare: &Self| {
            let rarest = rare.words.iter().filter(|(_, rarity)| *rarity >= rare.most.max(least));
            rarest.into_iter().any(|(key, _)| other.words.iter().any(|(word, _)| word == key))
        };
        has(self, other) || has(other, self)
    }
}

/// How rare the words of a document are: 1 for one that stands in a single row, less for a number.
fn rarity(side: &Side<'_>) -> HashMap<u32, f32> {
    let mut rows: HashMap<u32, f32> = HashMap::new();
    let mut counts = HashMap::new();
    for row in side.rows.values().flatten() {
        let mut seen = HashSet::new();
        for word in row.iter().filter(|word| seen.insert(side.items[**word].key)) {
            let has_letters = || side.word(*word).is_some_and(|word| word.text.contains(char::is_alphabetic));
            let key = side.items[*word].key;
            counts.entry(key).or_insert_with(|| if has_letters() { 1.0 } else { NUMBER });
            *rows.entry(key).or_default() += 1.0;
        }
    }
    rows.into_iter().map(|(key, rows)| (key, counts[&key] / rows)).collect()
}

/// The number of the row or line in which each item stands.
fn numbers(side: &Side<'_>, rows: &BTreeMap<usize, Vec<Words>>) -> Vec<Option<usize>> {
    let mut of = vec![None; side.items.len()];
    for (number, row) in rows.values().flatten().enumerate() {
        row.iter().for_each(|word| of[*word] = Some(number));
    }
    of
}

impl Rows {
    fn new(side: &Side<'_>, of: &[Option<usize>], links: &[Option<Link>], others: &[Option<usize>]) -> Self {
        let rarity = rarity(side);
        let mut common = vec![false; side.items.len()];
        let mut rows = Vec::new();
        for (number, page) in &side.rows {
            for (n, row) in page.iter().enumerate() {
                let beside = [n.checked_sub(1), Some(n + 1)].map(|n| n.and_then(|n| page.get(n)));
                let shared = shared(side, row, &beside);
                let is_like_others = LIKE * shared.iter().filter(|shared| **shared).count() >= row.len();
                row.iter().zip(shared).for_each(|(word, shared)| common[*word] = shared || is_like_others);
                let partner = |word: &usize| links[*word].and_then(|link| others[link.item]);
                let partners = row.iter().filter_map(partner).collect();
                rows.push(Row {
                    words: Rarities::new(side, row, &rarity),
                    partners,
                    beside: [None; 2],
                    is_own: [false; 2],
                    page: *number,
                });
            }
        }
        let mut above = None;
        for (n, row) in rows.iter_mut().enumerate() {
            row.see(0, above);
            above = if row.partners.is_empty() { above } else { Some((n, row.page)) };
        }
        let mut below = None;
        for (n, row) in rows.iter_mut().enumerate().rev() {
            row.see(1, below);
            below = if row.partners.is_empty() { below } else { Some((n, row.page)) };
        }
        let lines = side.lines.values().flatten().map(|line| Rarities::new(side, line, &rarity)).collect();
        Self { rows, of: of.to_vec(), common, lines, line_of: numbers(side, &side.lines) }
    }
}

/// For each word of a row, whether a row beside it has the same one at this place, as counted from
/// one of the ends.
fn shared(side: &Side<'_>, row: &Words, beside: &[Option<&Words>]) -> Vec<bool> {
    let key = |word: &usize| side.items[*word].key;
    let is_at = |other: &Words, place: Option<usize>, word: &usize| {
        place.and_then(|place| other.get(place)).is_some_and(|other| key(other) == key(word))
    };
    let is_shared = |(n, word): (usize, &usize)| {
        beside.iter().flatten().any(|other| {
            is_at(other, Some(n), word) || is_at(other, (n + other.len()).checked_sub(row.len()), word)
        })
    };
    row.iter().enumerate().map(is_shared).collect()
}
