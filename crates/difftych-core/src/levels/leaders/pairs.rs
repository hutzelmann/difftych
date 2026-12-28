//! Which lines with dots belong together.

use std::collections::BTreeMap;

use super::super::links::{Link, Links};
use super::super::rows::Words;
use super::{Leader, Leaders};

/// The lines that belong together, each with at most one other: first those that share most of their titles.
/// A line of which no word of the title is left goes with the one that took its place among the others.
pub fn find(links: &Links<'_, '_>, old: &Leaders, new: &Leaders) -> BTreeMap<usize, usize> {
    let mut pairs = Pairs::default();
    let title = |leader: &Leader| leader.title(links.sides.before);
    pairs.add(votes(links, old, new, title, |j, word| new.all[j].title(links.sides.after).contains(&word)));
    let titled = pairs.ahead.clone();
    let all = |leader: &Leader| leader.beside.iter().chain(&leader.dots).copied().collect();
    let mut others = votes(links, old, new, all, |_, _| true);
    others.retain(|(_, i, j)| takes_place(&titled, *i, *j));
    pairs.add(others);
    pairs.ahead
}

#[derive(Default)]
struct Pairs {
    ahead: BTreeMap<usize, usize>,
    back: BTreeMap<usize, usize>,
}

impl Pairs {
    /// Takes the pairs with the most votes first, as far as both lines are free.
    fn add(&mut self, mut votes: Vec<(usize, usize, usize)>) {
        votes.sort_unstable_by(|a, b| b.0.cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        for (_, i, j) in votes {
            if !self.ahead.contains_key(&i) && !self.back.contains_key(&j) {
                self.ahead.insert(i, j);
                self.back.insert(j, i);
            }
        }
    }
}

/// How many of some words of each earlier line have their partner in each later line, where it `counts`.
fn votes(
    links: &Links<'_, '_>,
    old: &Leaders,
    new: &Leaders,
    words: impl Fn(&Leader) -> Words,
    counts: impl Fn(usize, usize) -> bool,
) -> Vec<(usize, usize, usize)> {
    let mut votes: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (i, leader) in old.all.iter().enumerate() {
        for link in words(leader).into_iter().filter_map(|word| links.before()[word]) {
            if let Some(j) = new.at.get(&link.item).filter(|j| counts(**j, link.item)) {
                *votes.entry((i, *j)).or_default() += 1;
            }
        }
    }
    votes.into_iter().map(|((i, j), votes)| (votes, i, j)).collect()
}

/// Whether two lines are as far behind the nearest line with a known partner, or before it.
fn takes_place(known: &BTreeMap<usize, usize>, i: usize, j: usize) -> bool {
    let (above, below) = (known.range(..i).next_back(), known.range(i..).next());
    let is_beside = |(a, b): (&usize, &usize)| i + b == j + a;
    known.is_empty() || above.is_some_and(is_beside) || below.is_some_and(is_beside)
}

/// Parts the dots and what stands behind them from other lines than their own.
pub fn part_others(links: &mut Links<'_, '_>, old: &Leaders, new: &Leaders, pairs: &BTreeMap<usize, usize>) {
    let back: BTreeMap<usize, usize> = pairs.iter().map(|(i, j)| (*j, *i)).collect();
    let gone = strangers(links.before(), old, new, pairs);
    let come = strangers(links.after(), new, old, &back);
    gone.into_iter().for_each(|word| links.part_before(word));
    come.into_iter().for_each(|word| links.part_after(word));
}

/// The dots and the words behind them that have their partner in a line of another title.
fn strangers(
    links: &[Option<Link>],
    here: &Leaders,
    there: &Leaders,
    pairs: &BTreeMap<usize, usize>,
) -> Words {
    let mut found = Words::new();
    for (n, leader) in here.all.iter().enumerate() {
        let is_strange = |word: &usize| {
            let line = links[*word].and_then(|link| there.at.get(&link.item));
            line.is_some_and(|line| pairs.get(&n) != Some(line))
        };
        found.extend(leader.dots.iter().chain(leader.behind()).copied().filter(is_strange));
    }
    found
}
