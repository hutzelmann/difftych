//! The order in which pairs are listed when a page is in several of them.

use std::collections::{BTreeMap, BTreeSet};

use crate::result::PagePair;

/// Puts, for each page, the pair that shares the most before its other pairs, and leaves the order
/// as it is wherever that is possible. A pair waits until all better ones of its pages are out.
pub fn best_first(pages: Vec<PagePair>, shared: impl Fn(&PagePair) -> usize) -> Vec<PagePair> {
    let mut of_page: BTreeMap<(bool, usize), Vec<usize>> = BTreeMap::new();
    for (index, pair) in pages.iter().enumerate() {
        for page in [pair.before.map(|page| (false, page)), pair.after.map(|page| (true, page))] {
            page.into_iter().for_each(|page| of_page.entry(page).or_default().push(index));
        }
    }
    // Each pair is held back by the next better one of the same page.
    let mut behind: Vec<Vec<usize>> = vec![Vec::new(); pages.len()];
    let mut waits = vec![0usize; pages.len()];
    for pairs in of_page.values_mut().filter(|pairs| pairs.len() > 1) {
        pairs.sort_by_key(|index| (std::cmp::Reverse(shared(&pages[*index])), *index));
        for two in pairs.windows(2) {
            behind[two[0]].push(two[1]);
            waits[two[1]] += 1;
        }
    }
    let mut ready: BTreeSet<usize> = (0..pages.len()).filter(|index| waits[*index] == 0).collect();
    let mut pages: Vec<Option<PagePair>> = pages.into_iter().map(Some).collect();
    let mut listed = Vec::with_capacity(pages.len());
    while let Some(index) = ready.pop_first() {
        listed.extend(pages[index].take());
        for next in &behind[index] {
            waits[*next] -= 1;
            if waits[*next] == 0 {
                ready.insert(*next);
            }
        }
    }
    listed
}
