//! Pages whose text flowed on from other pages: a page that was split, pages that became one, and
//! pages that new text pushed on.
//!
//! Words in a row tell where a text came from; single words stand in any new text by chance. So the
//! runs are shared out first and single words after them, which short lines and tables need. What a page
//! shares with its partner is no text that flowed on, so each time the partner takes its part first.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::chain::{Fit, gap};
use super::content::{Contents, Library};

/// So many words in a row are the same text and no chance.
const RUN: usize = 4;
/// So much of a page must come from pages that have a partner and lost it.
const FLOWED: f64 = 0.15;
/// So much must come from all pages if some of them have no partner either, since two texts about one
/// subject may well share a sentence, and so much from one page if single words are counted.
const MOSTLY: f64 = 0.5;
/// So many places of the same words are looked at.
const MOST: usize = 16;
/// Stands behind the last word of a page, so that a page of few words finds the end of another one.
const END: u32 = u32::MAX;

/// One document seen from the other one: `from` holds the pages a text came from, `to` those it went to.
pub struct Way<'a> {
    pub from: &'a BTreeMap<usize, Contents>,
    pub to: &'a BTreeMap<usize, Contents>,
    /// Pairs in the order of both documents, `before` in `from` and `after` in `to`.
    pub chain: Vec<Fit>,
    pub free_from: &'a BTreeSet<usize>,
    pub free_to: &'a BTreeSet<usize>,
}

impl Way<'_> {
    /// For each page of `to` without a partner the page that lost the most text to it. What came from
    /// others is told by the words, as on pages that have a partner.
    pub fn pairs(&self, library: &Library<'_>) -> Vec<(usize, usize)> {
        let ranges: Vec<(usize, (usize, usize))> =
            self.free_to.iter().map(|page| (*page, self.around(*page))).collect();
        let mut rests = Rests::new(self.sources(&ranges));
        let partners: Vec<(usize, Vec<u32>)> = self
            .chain
            .iter()
            .filter_map(|fit| {
                Some((fit.before, rests.take(self.to.get(&fit.after)?, (fit.before, fit.before)).left))
            })
            .collect();
        let taken: Vec<_> = ranges
            .into_iter()
            .filter_map(|(page, range)| Some((page, range, rests.take(self.to.get(&page)?, range))))
            .collect();
        for (from, words) in &partners {
            rests.take_single(words, *from);
        }
        let mut found = Vec::new();
        for (page, range, Taken { runs, left }) in taken {
            let mut parts: BTreeMap<usize, f64> = BTreeMap::new();
            for (from, words) in runs {
                *parts.entry(from).or_default() += library.weight(words);
            }
            let all = library.weight(&left) + parts.values().sum::<f64>();
            let lost: f64 =
                parts.iter().filter(|(from, _)| !self.free_from.contains(from)).map(|(_, part)| part).sum();
            if lost < FLOWED * all && parts.values().sum::<f64>() < MOSTLY * all {
                // Of the pages between the two pairs around only those of the pairs have a partner.
                for from in BTreeSet::from([range.0, range.1]) {
                    if !self.free_from.contains(&from) {
                        let part = library.weight(&rests.take_single(&left, from));
                        *parts.entry(from).or_default() += part;
                    }
                }
                parts.retain(|_, part| *part > 0.0 && *part >= MOSTLY * all);
            }
            // Of equally good ones the last. Rounded, since the parts were added up in any order.
            let most = parts.iter().max_by_key(|(from, part)| ((**part * 1e6).round() as u64, **from));
            found.extend(most.map(|(from, _)| (*from, page)));
        }
        found
    }

    /// The first and the last page of `from` between the pairs around a page of `to`, with those.
    fn around(&self, page: usize) -> (usize, usize) {
        let next = gap(&self.chain, page, |fit| fit.after);
        let last = next.checked_sub(1).map_or(0, |last| self.chain[last].before);
        (last, self.chain.get(next).map_or(usize::MAX, |next| next.before))
    }

    /// The pages of `from` a text may have come from. A page that moved or that the caller named has
    /// its own partner and no other.
    fn sources(&self, ranges: &[(usize, (usize, usize))]) -> BTreeMap<usize, &[u32]> {
        let in_chain: BTreeSet<usize> = self.chain.iter().map(|fit| fit.before).collect();
        let mut found = BTreeMap::new();
        let mut known = None;
        for (_, range) in ranges.iter().filter(|(_, range)| known.replace(*range) != Some(*range)) {
            let pages = self.from.range(range.0..=range.1);
            let pages = pages.filter(|(page, _)| in_chain.contains(page) || self.free_from.contains(page));
            found.extend(pages.map(|(page, contents)| (*page, contents.order.as_slice())));
        }
        found
    }
}

/// What a page took from others.
struct Taken<'a> {
    /// Each with the page it stood on.
    runs: Vec<(usize, &'a [u32])>,
    /// Its other words.
    left: Vec<u32>,
}

/// The words of some pages that no other page has taken yet.
struct Rests<'a> {
    /// Each with whether it is taken.
    pages: BTreeMap<usize, (&'a [u32], Vec<bool>)>,
    /// Where each run stands: page and place, in order.
    places: HashMap<[u32; RUN], Vec<(usize, usize)>>,
}

impl<'a> Rests<'a> {
    fn new(sources: BTreeMap<usize, &'a [u32]>) -> Self {
        let mut places: HashMap<[u32; RUN], Vec<(usize, usize)>> = HashMap::new();
        for (page, words) in &sources {
            for at in 0..words.len() {
                places.entry(run(words, at)).or_default().push((*page, at));
            }
        }
        let pages = sources.into_iter().map(|(page, words)| (page, (words, vec![false; words.len()])));
        Self { pages: pages.collect(), places }
    }

    /// Takes the runs of `contents` that stand on the pages from `first` to `last`, the longest at
    /// each place.
    fn take<'b>(&mut self, contents: &'b Contents, (first, last): (usize, usize)) -> Taken<'b> {
        let words = contents.order.as_slice();
        let mut found = Taken { runs: Vec::new(), left: Vec::new() };
        let mut at = 0;
        while at < words.len() {
            let Some((length, page, place)) = self.longest(words, at, (first, last)) else {
                found.left.push(words[at]);
                at += 1;
                continue;
            };
            if let Some((_, taken)) = self.pages.get_mut(&page) {
                taken[place..place + length].fill(true);
            }
            found.runs.push((page, &words[at..at + length]));
            at += length;
        }
        found
    }

    /// Takes those of the words that a page still has, in any order.
    fn take_single(&mut self, words: &[u32], page: usize) -> Vec<u32> {
        let Some((there, taken)) = self.pages.get_mut(&page) else { return Vec::new() };
        let mut wanted: HashMap<u32, usize> = HashMap::new();
        words.iter().for_each(|word| *wanted.entry(*word).or_default() += 1);
        let mut found = Vec::new();
        for (word, taken) in there.iter().zip(taken).filter(|(_, taken)| !**taken) {
            if let Some(count) = wanted.get_mut(word).filter(|count| **count > 0) {
                *count -= 1;
                *taken = true;
                found.push(*word);
            }
        }
        found
    }

    /// The longest free run that begins at a word: its length, page and place. Only a page that holds
    /// no more words may be a shorter one.
    fn longest(&self, words: &[u32], at: usize, range: (usize, usize)) -> Option<(usize, usize, usize)> {
        let places = self.places.get(&run(words, at))?;
        let least = if at == 0 { RUN.min(words.len()) } else { RUN };
        let from = places.partition_point(|(page, _)| *page < range.0);
        let free =
            places[from..].iter().take_while(|(page, _)| *page <= range.1).filter_map(|(page, place)| {
                let (there, taken) = &self.pages[page];
                let same = words[at..].iter().zip(&there[*place..]).zip(&taken[*place..]);
                let length = same.take_while(|((one, other), taken)| one == other && !**taken).count();
                (length >= least).then_some((length, *page, *place))
            });
        // Of equally long ones the first.
        free.take(MOST).max_by_key(|(length, page, place)| (*length, std::cmp::Reverse((*page, *place))))
    }
}

/// The words from a place on.
fn run(words: &[u32], at: usize) -> [u32; RUN] {
    std::array::from_fn(|next| *words.get(at + next).unwrap_or(&END))
}
