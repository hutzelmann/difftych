//! The pages the caller chose to hear about, after the whole documents were compared.

use std::collections::BTreeSet;

use difftych_core::{Comparison, Run};

use crate::Compare;

/// Pages from 1. Without a choice every pair counts.
pub struct Only {
    before: BTreeSet<usize>,
    after: BTreeSet<usize>,
}

impl Only {
    pub fn new(arguments: &Compare) -> Self {
        let set = |pages: &[usize]| pages.iter().copied().collect();
        Self { before: set(&arguments.only_before), after: set(&arguments.only_after) }
    }

    /// The chosen pages of the earlier and the later document, in order.
    pub fn pages(&self) -> [Vec<usize>; 2] {
        [&self.before, &self.after].map(|pages| pages.iter().copied().collect())
    }

    /// Whether a pair of these pages is wanted.
    pub fn holds(&self, before: Option<usize>, after: Option<usize>) -> bool {
        let chosen = |pages: &BTreeSet<usize>, page: Option<usize>| page.is_some_and(|p| pages.contains(&p));
        (self.before.is_empty() && self.after.is_empty())
            || chosen(&self.before, before)
            || chosen(&self.after, after)
    }

    /// Leaves out the pairs that are not wanted. What is about the whole result stays.
    pub fn cut(&self, comparison: &mut Comparison) {
        comparison.pages.retain(|pair| self.holds(pair.before, pair.after));
        let mut runs: Vec<Run> = Vec::new();
        for run in std::mem::take(&mut comparison.unchanged) {
            for k in 0..run.count {
                let (before, after) = (run.before + k, run.after + k);
                if !self.holds(Some(before), Some(after)) {
                    continue;
                }
                match runs.last_mut() {
                    Some(last) if (last.before + last.count, last.after + last.count) == (before, after) => {
                        last.count += 1;
                    }
                    _ => runs.push(Run { before, after, count: 1 }),
                }
            }
        }
        comparison.unchanged = runs;
    }
}
