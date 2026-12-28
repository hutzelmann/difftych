//! Dots that fill a line up to what stands at its end, as in a table of contents. As many are drawn as fit,
//! so when the words before them get longer there are fewer, and nothing was taken away. A program draws them
//! as one word or each as its own.

use std::collections::{BTreeMap, HashMap};

use difftych_model::{Content, LEADER, is_dot};

use super::items::Side;
use super::links::{Link, Links, far};
use super::rows::Words;

/// Two lines end at one place within so much, in pt.
const FLUSH: f32 = 1.0;
/// What stands behind the dots ends where the gap to the next word is wider, in em.
const GAP: f32 = 2.0;

/// The dots of one line.
struct Leader {
    page: usize,
    dots: Words,
    /// The words before the dots and behind them.
    beside: Words,
    /// Where the first of these words starts and the last one ends.
    starts: f32,
    ends: f32,
    /// From one dot to the next.
    step: f32,
    count: usize,
}

/// Joins the dots that are left in lines that belong together.
pub fn join(links: &mut Links<'_, '_>) {
    let (old, new) = (Leaders::new(links.sides.before), Leaders::new(links.sides.after));
    if old.all.is_empty() || new.all.is_empty() {
        return;
    }
    for before in &old.all {
        let is_open = |links: &[Option<Link>], dots: &Words| dots.iter().any(|dot| links[*dot].is_none());
        let Some(after) = partner(links, before, &new) else { continue };
        let is_left = is_open(links.before(), &before.dots) || is_open(links.after(), &after.dots);
        if !is_left || !(fills(links, before, after) || old.is_flush(before) && new.is_flush(after)) {
            continue;
        }
        if !is_alike(before, after) || !links.same_writing(before.dots[0], after.dots[0], false) {
            continue;
        }
        let Some(by) = way(links, before, after) else { continue };
        let near = |(here, item): (&Side<'_>, usize), (there, dots): (&Side<'_>, &Words)| {
            let at = here.items[item].at.x;
            let gap = |dot: &usize| (there.items[*dot].at.x - at).abs();
            dots.iter().copied().min_by(|a, b| gap(a).total_cmp(&gap(b)))
        };
        let sides = links.sides;
        let ahead: Vec<(usize, usize)> = (before.dots.iter().copied())
            .filter(|dot| links.before()[*dot].is_none())
            .filter_map(|dot| Some((dot, near((sides.before, dot), (sides.after, &after.dots))?)))
            .collect();
        let back: Vec<(usize, usize)> = (after.dots.iter().copied())
            .filter(|dot| links.after()[*dot].is_none())
            .filter_map(|dot| Some((near((sides.after, dot), (sides.before, &before.dots))?, dot)))
            .collect();
        links.join_parts(&ahead, &back, by);
    }
}

/// The dots of one document, line by line.
struct Leaders {
    all: Vec<Leader>,
    /// The leader beside each word.
    at: HashMap<usize, usize>,
}

impl Leaders {
    fn new(side: &Side<'_>) -> Self {
        let mut all = Vec::new();
        for (page, rows) in &side.rows {
            for row in rows {
                leaders(side, *page, row, &mut all);
            }
        }
        let at = all.iter().enumerate().flat_map(|(n, one)| one.beside.iter().map(move |word| (*word, n)));
        Self { at: at.collect(), all }
    }

    /// Whether another line with dots ends at the same place across.
    fn is_flush(&self, leader: &Leader) -> bool {
        let same = |other: &&Leader| other.page == leader.page && (other.ends - leader.ends).abs() <= FLUSH;
        self.all.iter().filter(same).count() > 1
    }
}

/// Finds the dots of a row that stand before something.
fn leaders(side: &Side<'_>, page: usize, row: &Words, found: &mut Vec<Leader>) {
    let is_dots = |word: &usize| side.word(*word).is_some_and(|word| word.text.chars().all(is_dot));
    let is_near = |a: usize, b: usize| {
        let (Some(last), Some(next)) = (side.word(a), side.word(b)) else { return false };
        next.origin.x - last.end.x <= GAP * last.size.max(next.size)
    };
    for line in row.chunk_by(|a, b| is_near(*a, *b)) {
        let parts: Vec<&[usize]> = line.chunk_by(|a, b| is_dots(a) == is_dots(b)).collect();
        let [.., dots, behind] = parts[..] else { continue };
        let places = places(side, dots);
        if !is_dots(&dots[0]) || places.len() < 2 {
            continue;
        }
        let (Some(first), Some(last)) = (side.word(line[0]), side.word(behind[behind.len() - 1])) else {
            continue;
        };
        found.push(Leader {
            page,
            dots: dots.to_vec(),
            beside: line.iter().copied().filter(|word| !is_dots(word)).collect(),
            starts: first.origin.x,
            ends: last.end.x,
            step: (places[places.len() - 1] - places[0]) / (places.len() - 1) as f32,
            count: places.len(),
        });
    }
}

/// Where the dots stand across.
fn places(side: &Side<'_>, dots: &[usize]) -> Vec<f32> {
    let elements = dots.iter().flat_map(|dot| side.elements(*dot));
    let places = elements.filter_map(|element| match &element.content {
        Content::Glyph(glyph) => Some(glyph.origin.x),
        _ => None,
    });
    places.collect()
}

/// The later dots beside most of the partners of the words beside some earlier dots.
fn partner<'l>(links: &Links<'_, '_>, before: &Leader, new: &'l Leaders) -> Option<&'l Leader> {
    let mut votes: BTreeMap<usize, usize> = BTreeMap::new();
    for word in &before.beside {
        if let Some(leader) = links.before()[*word].and_then(|link| new.at.get(&link.item)) {
            *votes.entry(*leader).or_default() += 1;
        }
    }
    let (most, _) = votes.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))?;
    Some(&new.all[most])
}

/// Whether what stands behind the dots kept its end, on the page or as seen from the start of the line, so
/// that the dots only fill the room.
fn fills(links: &Links<'_, '_>, before: &Leader, after: &Leader) -> bool {
    let first = before.beside.first().zip(after.beside.first());
    let is_same = first.is_some_and(|(a, b)| links.before()[*a].is_some_and(|link| link.item == *b));
    let by = after.ends - before.ends;
    by.abs() <= FLUSH || is_same && (by - (after.starts - before.starts)).abs() <= FLUSH
}

/// Whether both are dots that fill a line, as far apart as before. A program may spread them, by less than
/// one more would need.
fn is_alike(before: &Leader, after: &Leader) -> bool {
    let fewer = before.count.min(after.count);
    let near = 1.0 / fewer as f32 + 0.02;
    before.count.max(after.count) >= LEADER && (before.step - after.step).abs() <= near * before.step
}

/// How far the line went: down as its words did, and across as far as the nearest of them.
fn way(links: &Links<'_, '_>, before: &Leader, after: &Leader) -> Option<[f32; 2]> {
    let ways = before.beside.iter().filter_map(|word| links.before()[*word]);
    let of_line = ways.filter(|link| after.beside.contains(&link.item)).map(|link| link.by);
    of_line.min_by(|a, b| far(*a).total_cmp(&far(*b)))
}
