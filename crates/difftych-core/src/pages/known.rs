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

    pub fn are_equal(&self, before: usize, after: usize) -> bool {
        self.digests.before[before].is_some() && self.digests.before[before] == self.digests.after[after]
    }

    /// The equal pages that keep their order and stand in long runs; all when no other is left.
    fn certain(&self) -> Vec<(usize, usize)> {
        let mut places: BTreeMap<Digest, Vec<usize>> = BTreeMap::new();
        for j in &self.free.after {
            if let Some(digest) = self.digests.after[*j] {
                places.entry(digest).or_default().push(*j);
            }
        }
        let mut fits = Vec::new();
        for i in &self.free.before {
            let Some(places) = self.digests.before[*i].and_then(|digest| places.get(&digest)) else {
                continue;
            };
            let mut near = places.clone();
            near.sort_by_key(|j| (j.abs_diff(*i), *j));
            // A page that occurs only once says more about where one is.
            let weight = 1.0 / places.len() as f64;
            fits.extend(near.into_iter().take(MOST).map(|j| Fit { before: *i, after: j, weight }));
        }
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

    #[test]
    fn named_pages_are_read_unless_they_are_equal() {
        let pages = digests([1, 2, 3]);
        let known = Known::new(&pages, &pages, &[[0, 0], [1, 2]]);
        assert_eq!(known.to_read().before, [1, 2]);
        assert_eq!(known.to_read().after, [1, 2]);
    }
}
