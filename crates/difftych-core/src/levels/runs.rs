//! Finds partners for texts: equal lines that follow each other on both sides, column by column.
//!
//! A row over two columns holds two lines that have nothing to do with each other. When only one of the
//! columns moves, no row stays the same, and where a text repeats itself the rows would meet others by
//! chance. The lines of each column are still the same, one after the other. A text in one column needs none
//! of this: its lines are its rows.

use std::collections::HashMap;
use std::iter::successors;

use super::items::Side;
use super::lines::Lines;
use super::links::Links;
use super::rows::Words;

/// Lines of fewer words may be cells of a table, which are the same by chance.
const WORDS: usize = 4;
/// So many such lines beside others make a column of text.
const LINES: usize = 4;
/// A run must have so many times as many words as any other one that shares a line with it.
const CLEAR: usize = 2;
/// Lines that occur in more pairs than this say nothing.
const MOST: usize = 400;
/// How often at most the lines are gone through: what was joined may leave another run without a rival.
const ROUNDS: usize = 8;

/// The lines of one document as they follow each other.
struct Text<'s> {
    lines: Vec<&'s Words>,
    keys: Vec<(usize, Vec<u32>)>,
    next: Vec<Option<usize>>,
    previous: Vec<Option<usize>>,
    /// Whether a line has enough words and something else stands in its row, as in two columns.
    counts: Vec<bool>,
}

impl<'s> Text<'s> {
    fn new(side: &'s Side<'_>) -> Self {
        Self::of(side, side.lines.values().flatten().collect(), side.rows.values().flatten())
    }

    fn of<'r>(side: &Side<'_>, lines: Vec<&'s Words>, rows: impl Iterator<Item = &'r Words>) -> Self {
        let starts: HashMap<usize, usize> = lines.iter().enumerate().map(|(n, line)| (line[0], n)).collect();
        let next: Vec<Option<usize>> = lines
            .iter()
            .map(|line| starts.get(&side.items[line[line.len() - 1]].place.next?).copied())
            .collect();
        let mut previous = vec![None; lines.len()];
        for (n, next) in next.iter().enumerate() {
            if let Some(next) = next {
                previous[*next] = Some(n);
            }
        }
        let in_row: HashMap<usize, usize> =
            rows.flat_map(|row| row.iter().map(|word| (*word, row.len()))).collect();
        let is_beside = |line: &Words| in_row.get(&line[0]).is_some_and(|words| *words > line.len());
        let counts = lines.iter().map(|line| line.len() >= WORDS && is_beside(line)).collect();
        let key = |line: &&Words| {
            (side.items[line[0]].group, line.iter().map(|word| side.items[*word].key).collect())
        };
        Self { keys: lines.iter().map(key).collect(), lines, next, previous, counts }
    }
}

/// The lines of each page from top to bottom, but those of a column of text together, and those of a shorter
/// text beside one. Cells of a table stay with their row.
pub fn column_by_column(side: &Side<'_>) -> Lines {
    let in_order = |page: usize, lines: &Vec<Words>| {
        let text = Text::of(side, lines.iter().collect(), side.rows.get(&page).into_iter().flatten());
        let firsts = (0..lines.len()).filter(|line| text.previous[*line].is_none());
        let mut texts: Vec<Vec<usize>> =
            firsts.map(|first| successors(Some(first), |line| text.next[*line]).collect()).collect();
        let long = |column: &[usize]| column.iter().filter(|line| lines[**line].len() >= WORDS).count();
        // A column of cells may have a longer one here and there.
        let is_beside = |column: &Vec<usize>| {
            column.iter().any(|line| text.counts[*line]) && 2 * long(column) >= column.len()
        };
        if !texts.iter().any(|column| long(column) >= LINES && is_beside(column)) {
            return lines.clone();
        }
        // All other lines stand for themselves.
        let (mut ordered, others): (Vec<_>, Vec<_>) = texts.drain(..).partition(is_beside);
        ordered.extend(others.into_iter().flatten().map(|line| vec![line]));
        ordered.sort_unstable_by_key(|lines| lines[0]);
        ordered.into_iter().flatten().map(|line| lines[line].clone()).collect()
    };
    side.lines.iter().map(|(page, lines)| (*page, in_order(*page, lines))).collect()
}

/// Equal lines, each pair behind the one before it, and how many words speak for them.
struct Run {
    pairs: Vec<(usize, usize)>,
    words: usize,
}

pub fn join(links: &mut Links<'_, '_>) {
    let (old, new) = (Text::new(links.sides.before), Text::new(links.sides.after));
    let mut same: HashMap<&(usize, Vec<u32>), [Vec<usize>; 2]> = HashMap::new();
    for (which, text) in [&old, &new].into_iter().enumerate() {
        for (n, key) in text.keys.iter().enumerate() {
            same.entry(key).or_default()[which].push(n);
        }
    }
    same.retain(|_, [old, new]| (1..=MOST).contains(&(old.len() * new.len())));
    let mut pairs: Vec<(usize, usize)> =
        same.values().flat_map(|[old, new]| old.iter().flat_map(|i| new.iter().map(|j| (*i, *j)))).collect();
    pairs.sort_unstable();
    for _ in 0..ROUNDS {
        pairs.retain(|(i, j)| is_free(links, &old, &new, (*i, *j)));
        let clear = clear(runs(&old, &new, &pairs));
        if clear.is_empty() {
            break;
        }
        for (i, j) in clear {
            old.lines[i].iter().zip(new.lines[j]).for_each(|(before, after)| links.join(*before, *after));
        }
    }
}

fn is_free(links: &Links<'_, '_>, old: &Text<'_>, new: &Text<'_>, (i, j): (usize, usize)) -> bool {
    old.lines[i].iter().zip(new.lines[j]).all(|(before, after)| links.is_free(*before, *after))
}

/// The longest runs of the given pairs, those with the most words first.
fn runs(old: &Text<'_>, new: &Text<'_>, pairs: &[(usize, usize)]) -> Vec<Run> {
    let step = |to: [Option<usize>; 2]| {
        let [Some(i), Some(j)] = to else { return None };
        pairs.binary_search(&(i, j)).is_ok().then_some((i, j))
    };
    let mut runs = Vec::new();
    for first in pairs.iter().copied().filter(|(i, j)| step([old.previous[*i], new.previous[*j]]).is_none()) {
        let pairs: Vec<(usize, usize)> =
            successors(Some(first), |(i, j)| step([old.next[*i], new.next[*j]])).collect();
        if pairs.iter().filter(|(i, j)| old.counts[*i] || new.counts[*j]).count() >= LINES {
            let long = pairs.iter().map(|(i, _)| old.lines[*i].len()).filter(|words| *words >= WORDS);
            runs.push(Run { words: long.sum(), pairs });
        }
    }
    runs.sort_by(|a, b| b.words.cmp(&a.words).then(a.pairs[0].cmp(&b.pairs[0])));
    runs
}

/// The pairs of all runs that no other one comes near to.
fn clear(runs: Vec<Run>) -> Vec<(usize, usize)> {
    let mut most: [HashMap<usize, [(usize, usize); 2]>; 2] = Default::default();
    for (n, run) in runs.iter().enumerate() {
        for (i, j) in &run.pairs {
            for (which, line) in [*i, *j].into_iter().enumerate() {
                // The runs come in order, so the first two at a line are the longest ones there.
                let [first, second] = most[which].entry(line).or_default();
                if first.0 == 0 {
                    *first = (run.words, n);
                } else if second.0 == 0 {
                    *second = (run.words, n);
                }
            }
        }
    }
    let is_clear = |(n, run): &(usize, Run)| {
        run.pairs.iter().all(|(i, j)| {
            [*i, *j].into_iter().enumerate().all(|(which, line)| {
                let others = most[which][&line].iter().filter(|(_, other)| other != n);
                others.into_iter().all(|(words, _)| CLEAR * words <= run.words)
            })
        })
    };
    runs.into_iter().enumerate().filter(is_clear).flat_map(|(_, run)| run.pairs).collect()
}
