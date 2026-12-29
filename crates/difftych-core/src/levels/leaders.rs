//! Dots that fill a line up to what stands at its end, as in a table of contents. As many are drawn as fit,
//! so when the words before them get longer there are fewer, and nothing was taken away. A program draws them
//! as one word or each as its own.
//!
//! The title of such a line decides what the rest of it is compared with. When an entry is added, the dots and
//! the number of the next one stood where its own are now, and say nothing about it.

mod pairs;

use std::collections::{BTreeMap, HashMap};

use difftych_model::{Content, LEADER, is_dot};

use super::items::Side;
use super::links::{Link, Links, far};
use super::rows::Words;

/// Two lines end at one place within so much, in pt.
const FLUSH: f32 = 1.0;
/// What stands behind the dots ends where the gap to the next word is wider, in em.
const GAP: f32 = 2.0;

/// A line with dots, or one without among them, as that of a chapter in a table of contents.
struct Leader {
    page: usize,
    /// None in a line without.
    dots: Words,
    /// The words before the dots and behind them, and how many of them stand before.
    beside: Words,
    ahead: usize,
    /// Where the first of these words starts and the last one ends.
    starts: f32,
    ends: f32,
    /// From one dot to the next.
    step: f32,
    count: usize,
}

/// The lines of both documents from top to bottom and which of them belong together. All others are removed
/// or new.
#[derive(Default)]
pub struct Entries {
    pub before: Vec<Entry>,
    pub after: Vec<Entry>,
    pub pairs: BTreeMap<usize, usize>,
}

pub struct Entry {
    /// The words before the dots.
    pub title: Words,
    /// The only word behind them, if it is one.
    pub number: Option<usize>,
}

/// Compares each line with that of the same title: gives up the partners its dots and what stands behind them
/// have in other lines, and joins them with those of its own.
pub fn settle(links: &mut Links<'_, '_>) -> Entries {
    let (old, new) = (Leaders::new(links.sides.before), Leaders::new(links.sides.after));
    if old.all.is_empty() && new.all.is_empty() {
        return Entries::default();
    }
    let pairs = pairs::find(links, &old, &new);
    pairs::part_others(links, &old, &new, &pairs);
    for (i, j) in &pairs {
        let (before, after) = (&old.all[*i], &new.all[*j]);
        for (word, other) in before.behind().iter().zip(after.behind()) {
            let key = |side: &Side<'_>, word: usize| side.items[word].key;
            if key(links.sides.before, *word) == key(links.sides.after, *other)
                && links.is_free(*word, *other)
            {
                links.join(*word, *other);
            }
        }
        let has_dots = !before.dots.is_empty() && !after.dots.is_empty();
        if has_dots && (fills(links, before, after) || old.is_flush(before) && new.is_flush(after)) {
            join_dots(links, before, after);
        }
    }
    let entries = |lines: &Leaders| lines.all.iter().map(Leader::entry).collect();
    Entries { before: entries(&old), after: entries(&new), pairs }
}

/// Joins the dots that are left in two lines.
fn join_dots(links: &mut Links<'_, '_>, before: &Leader, after: &Leader) {
    let is_open = |links: &[Option<Link>], dots: &Words| dots.iter().any(|dot| links[*dot].is_none());
    let is_left = is_open(links.before(), &before.dots) || is_open(links.after(), &after.dots);
    if !is_left || !is_alike(before, after) || !links.same_writing(before.dots[0], after.dots[0], false) {
        return;
    }
    let Some(by) = way(links, before, after) else { return };
    // What stands behind the dots is found by the last one, so the last ones meet, however many there are.
    let [old, new] = [before, after].map(|line| line.dots[line.dots.len() - 1]);
    if links.before()[old].is_none_or(|link| link.item != new) {
        links.part_before(old);
        links.part_after(new);
    }
    let sides = links.sides;
    let near = |dot: usize, (here, dots): (&Side<'_>, &Words), (there, others): (&Side<'_>, &Words)| {
        if dots.last() == Some(&dot) {
            return others.last().copied();
        }
        let gap = |other: &usize| (there.items[*other].at.x - here.items[dot].at.x).abs();
        others.iter().copied().min_by(|a, b| gap(a).total_cmp(&gap(b)))
    };
    let (old, new) = ((sides.before, &before.dots), (sides.after, &after.dots));
    let ahead: Vec<(usize, usize)> = (before.dots.iter().copied())
        .filter(|dot| links.before()[*dot].is_none())
        .filter_map(|dot| Some((dot, near(dot, old, new)?)))
        .collect();
    let back: Vec<(usize, usize)> = (after.dots.iter().copied())
        .filter(|dot| links.after()[*dot].is_none())
        .filter_map(|dot| Some((near(dot, new, old)?, dot)))
        .collect();
    links.join_parts(&ahead, &back, by);
}

impl Leader {
    fn behind(&self) -> &[usize] {
        &self.beside[self.ahead..]
    }

    fn entry(&self) -> Entry {
        let number = if let [word] = self.behind() { Some(*word) } else { None };
        Entry { title: self.beside[..self.ahead].to_vec(), number }
    }

    /// The words that tell which line this is. The number in front of a title may pass to another one.
    fn title(&self, side: &Side<'_>) -> Words {
        let ahead = &self.beside[..self.ahead];
        let named: Words = ahead.iter().copied().filter(|word| has_letters(side, *word)).collect();
        if named.is_empty() { ahead.to_vec() } else { named }
    }
}

fn has_letters(side: &Side<'_>, word: usize) -> bool {
    side.word(word).is_some_and(|word| word.text.contains(char::is_alphabetic))
}

/// The dots of one document, line by line.
struct Leaders {
    all: Vec<Leader>,
    /// The line of each word and dot.
    at: HashMap<usize, usize>,
}

impl Leaders {
    fn new(side: &Side<'_>) -> Self {
        let mut all = Vec::new();
        for (page, rows) in &side.rows {
            let first = all.len();
            rows.iter().for_each(|row| leaders(side, *page, row, &mut all));
            let ends: Vec<f32> =
                all[first..].iter().filter(|one| !one.dots.is_empty()).map(|one| one.ends).collect();
            let mut own = all.split_off(first);
            own.retain(|one| !one.dots.is_empty() || ends.iter().any(|end| (end - one.ends).abs() <= FLUSH));
            all.extend(own);
        }
        let at = all
            .iter()
            .enumerate()
            .flat_map(|(n, one)| one.beside.iter().chain(&one.dots).map(move |word| (*word, n)));
        Self { at: at.collect(), all }
    }

    /// Whether another line with dots ends at the same place across.
    fn is_flush(&self, leader: &Leader) -> bool {
        let same = |other: &&Leader| other.page == leader.page && (other.ends - leader.ends).abs() <= FLUSH;
        self.all.iter().filter(same).count() > 1
    }
}

/// Finds the dots of a row that stand before something, and numbers far behind words. Those are of the same
/// kind only if they end where such a line with dots does.
fn leaders(side: &Side<'_>, page: usize, row: &Words, found: &mut Vec<Leader>) {
    let is_dots = |word: &usize| side.word(*word).is_some_and(|word| word.text.chars().all(is_dot));
    let is_near = |a: usize, b: usize| {
        let (Some(last), Some(next)) = (side.word(a), side.word(b)) else { return false };
        next.origin.x - last.end.x <= GAP * last.size.max(next.size)
    };
    let lines: Vec<&[usize]> = row.chunk_by(|a, b| is_near(*a, *b)).collect();
    let mut add = |ahead: Words, dots: &[usize], behind: &[usize]| {
        let first = ahead.first().or(dots.first()).and_then(|word| side.word(*word));
        let Some((first, last)) = first.zip(behind.last().and_then(|word| side.word(*word))) else { return };
        let places = places(side, dots);
        let steps = places.len().saturating_sub(1).max(1);
        found.push(Leader {
            page,
            dots: dots.to_vec(),
            ahead: ahead.len(),
            beside: ahead.into_iter().chain(behind.iter().copied()).collect(),
            starts: first.origin.x,
            ends: last.end.x,
            step: places.last().zip(places.first()).map_or(0.0, |(last, first)| last - first) / steps as f32,
            count: places.len(),
        });
    };
    for (n, line) in lines.iter().enumerate() {
        let parts: Vec<&[usize]> = line.chunk_by(|a, b| is_dots(a) == is_dots(b)).collect();
        if let [ahead @ .., dots, behind] = &parts[..]
            && is_dots(&dots[0])
            && places(side, dots).len() > 1
        {
            let ahead = ahead.iter().copied().flatten().copied().filter(|word| !is_dots(word));
            add(ahead.collect(), dots, behind);
        } else if let ([number], Some(title)) = (line, n.checked_sub(1).map(|n| lines[n]))
            && !has_letters(side, *number)
            && title.iter().any(|word| has_letters(side, *word))
        {
            add(title.to_vec(), &[], line);
        }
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
