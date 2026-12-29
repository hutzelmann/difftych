//! What the digests tell before any page is read.

use std::collections::{BTreeMap, BTreeSet};

use difftych_model::Digest;

use super::chain::{Fit, heaviest};
use crate::result::Sides;

/// Equal pages in a row that are certain to belong together, whatever stands around them. Shorter
/// runs are read: a blank page fits anywhere.
const CERTAIN: usize = 4;
/// So many pages at each end of such a run are read as well. They show what stands on all pages of
/// the document, such as a footer.
const BESIDE: usize = 2;
/// So many pages all over the document tell what stands on many of them, when only some pairs are wanted. A
/// footer that is on more than half of the pages is hardly ever on fewer than half of these.
const SPREAD: usize = 24;
/// So many partners of a page are looked at when many pages are equal.
const MOST: usize = 64;

/// Pairs that need no reading, and what is left. Pages count from 0.
pub struct Known {
    /// What the caller named.
    pub named: Vec<(usize, usize)>,
    /// Equal pages in long runs, in order.
    pub equal: Vec<(usize, usize)>,
    /// All other pages.
    pub free: Sides<BTreeSet<usize>>,
    to_read: Sides<Vec<usize>>,
    digests: Sides<Vec<Option<Digest>>>,
}

impl Known {
    pub fn new(before: &[Option<Digest>], after: &[Option<Digest>], named: &[[usize; 2]]) -> Self {
        let digests = Sides { before: before.to_vec(), after: after.to_vec() };
        let named: Vec<(usize, usize)> = named.iter().map(|[before, after]| (*before, *after)).collect();
        let mut free = Sides {
            before: (0..before.len()).collect::<BTreeSet<_>>(),
            after: (0..after.len()).collect::<BTreeSet<_>>(),
        };
        for (i, j) in &named {
            free.before.remove(i);
            free.after.remove(j);
        }
        let mut known = Self { named, equal: Vec::new(), free, to_read: Sides::default(), digests };
        known.equal = known.certain();
        for (i, j) in &known.equal {
            known.free.before.remove(i);
            known.free.after.remove(j);
        }
        known.to_read = known.needed();
        known
    }

    pub fn to_read(&self) -> &Sides<Vec<usize>> {
        &self.to_read
    }

    /// What is read of [`Self::to_read`] when only the named pairs are wanted: these, the pages beside them,
    /// on which a table may go on, and some all over the document. `None` when that would save little.
    pub fn for_named(&self) -> Option<Sides<Vec<usize>>> {
        let differ = || self.named.iter().filter(|(i, j)| !self.are_equal(*i, *j));
        if differ().next().is_none() {
            return Some(Sides::default());
        }
        let some = |all: &[usize], named: BTreeSet<usize>| -> Vec<usize> {
            let mut pages: BTreeSet<usize> =
                (0..SPREAD).map(|n| all[n * (all.len() - 1) / (SPREAD - 1)]).collect();
            for page in &named {
                let from = all.partition_point(|other| other + BESIDE < *page);
                pages.extend(all[from..].iter().take_while(|other| **other <= page + BESIDE));
            }
            pages.into_iter().collect()
        };
        let pages = Sides {
            before: some(&self.to_read.before, differ().map(|(i, _)| *i).collect()),
            after: some(&self.to_read.after, differ().map(|(_, j)| *j).collect()),
        };
        let count = |pages: &Sides<Vec<usize>>| pages.before.len() + pages.after.len();
        (2 * count(&pages) <= count(&self.to_read)).then_some(pages)
    }

    /// The equal pages that are not read, unless told otherwise.
    pub fn all_equal(&self) -> Vec<(usize, usize)> {
        let named = self.named.iter().filter(|(i, j)| self.are_equal(*i, *j));
        self.equal.iter().chain(named).copied().collect()
    }

    /// Adds pages to those that are read.
    pub fn also_read(&mut self, pairs: &[(usize, usize)]) {
        let add = |pages: &mut Vec<usize>, more: Vec<usize>| {
            pages.extend(more);
            pages.sort_unstable();
            pages.dedup();
        };
        add(&mut self.to_read.before, pairs.iter().map(|(i, _)| *i).collect());
        add(&mut self.to_read.after, pairs.iter().map(|(_, j)| *j).collect());
    }

    pub fn are_equal(&self, before: usize, after: usize) -> bool {
        self.digests.before[before].is_some() && self.digests.before[before] == self.digests.after[after]
    }

    /// The free later pages with each digest, in order.
    fn places(&self) -> BTreeMap<Digest, Vec<usize>> {
        let mut places: BTreeMap<Digest, Vec<usize>> = BTreeMap::new();
        for j in &self.free.after {
            if let Some(digest) = self.digests.after[*j] {
                places.entry(digest).or_default().push(*j);
            }
        }
        places
    }

    /// All pairs of free pages that are equal, for each earlier page the nearest ones. A page that
    /// occurs only once says more about where one is and weighs more.
    pub fn equal_pairs(&self) -> Vec<Fit> {
        let places = self.places();
        let mut fits = Vec::new();
        for i in &self.free.before {
            let Some(places) = self.digests.before[*i].and_then(|digest| places.get(&digest)) else {
                continue;
            };
            let mut near = places.clone();
            near.sort_by_key(|j| (j.abs_diff(*i), *j));
            let weight = 1.0 / places.len() as f64;
            fits.extend(near.into_iter().take(MOST).map(|j| Fit { before: *i, after: j, weight }));
        }
        fits
    }

    /// The free pages that have an equal partner for certain: the other document holds as many
    /// copies or more.
    pub fn with_equal(&self) -> Sides<BTreeSet<usize>> {
        let after = self.places();
        let mut before: BTreeMap<Digest, Vec<usize>> = BTreeMap::new();
        for i in &self.free.before {
            if let Some(digest) = self.digests.before[*i] {
                before.entry(digest).or_default().push(*i);
            }
        }
        let mut found = Sides::<BTreeSet<usize>>::default();
        for (digest, old) in &before {
            let Some(new) = after.get(digest) else { continue };
            if old.len() <= new.len() {
                found.before.extend(old);
            }
            if new.len() <= old.len() {
                found.after.extend(new);
            }
        }
        found
    }

    /// The equal pages that keep their order and stand in long runs; all when no other is left.
    fn certain(&self) -> Vec<(usize, usize)> {
        let fits = self.equal_pairs();
        let chain: Vec<(usize, usize)> = heaviest(&fits).iter().map(|fit| (fit.before, fit.after)).collect();
        if chain.len() == self.free.before.len() && chain.len() == self.free.after.len() {
            return chain;
        }
        let runs = chain.chunk_by(|a, b| (a.0 + 1, a.1 + 1) == *b);
        let long = runs.filter(|run| {
            let different: BTreeSet<_> = run.iter().map(|(i, _)| self.digests.before[*i]).collect();
            different.len() >= CERTAIN
        });
        long.flatten().copied().collect()
    }

    fn needed(&self) -> Sides<Vec<usize>> {
        let mut needed = self.free.clone();
        let runs = self.equal.chunk_by(|a, b| (a.0 + 1, a.1 + 1) == *b);
        if !(needed.before.is_empty() && needed.after.is_empty()) {
            for run in runs {
                for (i, j) in run.iter().take(BESIDE).chain(run.iter().rev().take(BESIDE)) {
                    needed.before.insert(*i);
                    needed.after.insert(*j);
                }
            }
        }
        for (i, j) in self.named.iter().filter(|(i, j)| !self.are_equal(*i, *j)) {
            needed.before.insert(*i);
            needed.after.insert(*j);
        }
        Sides { before: needed.before.into_iter().collect(), after: needed.after.into_iter().collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::Known;
    use difftych_model::Digest;

    fn digests(pages: impl IntoIterator<Item = u128>) -> Vec<Option<Digest>> {
        pages.into_iter().map(|page| Some(Digest(page))).collect()
    }

    fn read(before: &[Option<Digest>], after: &[Option<Digest>]) -> (Vec<usize>, Vec<usize>) {
        let known = Known::new(before, after, &[]);
        (known.to_read().before.clone(), known.to_read().after.clone())
    }

    #[test]
    fn equal_documents_are_not_read() {
        let pages = digests([1, 2, 2, 3]);
        assert_eq!(read(&pages, &pages), (vec![], vec![]));
        // Without digests everything is read.
        assert_eq!(read(&[None, None], &[None]), (vec![0, 1], vec![0]));
    }

    #[test]
    fn around_a_changed_page_two_pages_on_each_side_are_read() {
        let before = digests(0..100);
        let mut after = before.clone();
        after[50] = Some(Digest(999));
        let (old, new) = read(&before, &after);
        assert_eq!(old, [0, 1, 48, 49, 50, 51, 52, 98, 99]);
        assert_eq!(old, new);
    }

    #[test]
    fn a_blank_page_is_no_landmark() {
        let known = Known::new(&digests([7, 1, 2]), &digests([11, 12, 7]), &[]);
        assert!(known.equal.is_empty());
        assert_eq!(known.to_read().before, [0, 1, 2]);
    }

    /// A footer on half of the pages may be on few of those at one end.
    #[test]
    fn few_pages_for_a_named_pair_are_from_all_over_the_document() {
        let after = digests(1000..1100);
        let few = Known::new(&digests(0..100), &after, &[[50, 50]]).for_named().expect("few of 100 pages");
        assert_eq!(few.before, few.after);
        assert_eq!((few.before.first(), few.before.last()), (Some(&0), Some(&99)));
        assert!(few.before.windows(2).all(|two| two[1] - two[0] <= 5), "{few:?}");
        assert!((48..=52).all(|page| few.before.contains(&page)), "{few:?}");
        assert!(few.before.len() <= 29, "{few:?}");
    }

    #[test]
    fn named_pages_are_read_unless_they_are_equal() {
        let pages = digests([1, 2, 3]);
        let known = Known::new(&pages, &pages, &[[0, 0], [1, 2]]);
        assert_eq!(known.to_read().before, [1, 2]);
        assert_eq!(known.to_read().after, [1, 2]);
    }
}
