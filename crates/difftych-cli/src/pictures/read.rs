//! Reads as many pages as it takes to compare those that are drawn.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use difftych_core::{Comparison, Pages, Plan, Sides};

use crate::Failure;
use crate::compare::{self, Side};
use crate::watch::Watch;

pub struct Compared {
    /// `None` when the comparison failed by a fault.
    pub comparison: Option<Comparison>,
    /// Pages that cannot be read, by their number from 0, each with a message.
    pub unreadable: Sides<BTreeMap<usize, String>>,
}

/// Compares only the named pairs. Few pages tell enough about the others, unless a rule needs more.
pub fn named(plan: &Plan<'_>, sides: Sides<&Side<'_>>, watch: &Watch) -> Compared {
    let mut read = Read::new(sides, watch);
    if let Some(few) = plan.for_named() {
        read.add(&few);
        // A fault may lie in a page that is not named, so all is tried once more.
        let compare = || plan.compare_named(&read.pages.before, &read.pages.after);
        if let Some(comparison) = catch_unwind(AssertUnwindSafe(compare)).ok().flatten() {
            return Compared { comparison: Some(comparison), unreadable: read.unreadable };
        }
    }
    read.add_all(plan);
    read.compare(plan)
}

/// Compares the whole documents. A page that cannot be read is a failure: which pages belong together is not
/// known then.
pub fn whole(plan: &Plan<'_>, sides: Sides<&Side<'_>>, watch: &Watch) -> Result<Compared, Failure> {
    let mut read = Read::new(sides, watch);
    read.add_all(plan);
    let Sides { before, after } = &read.unreadable;
    match before.values().chain(after.values()).next() {
        Some(message) => Err(Failure::Work(message.clone())),
        None => Ok(read.compare(plan)),
    }
}

/// The pages read so far.
struct Read<'a> {
    sides: Sides<&'a Side<'a>>,
    watch: &'a Watch,
    pages: Sides<Pages>,
    unreadable: Sides<BTreeMap<usize, String>>,
}

impl<'a> Read<'a> {
    fn new(sides: Sides<&'a Side<'a>>, watch: &'a Watch) -> Self {
        Self { sides, watch, pages: Sides::default(), unreadable: Sides::default() }
    }

    /// Reads those of the wanted pages that were not read yet.
    fn add(&mut self, wanted: &Sides<Vec<usize>>) {
        let (pages, unreadable) = (&mut self.pages, &mut self.unreadable);
        for (side, wanted, pages, unreadable) in [
            (self.sides.before, &wanted.before, &mut pages.before, &mut unreadable.before),
            (self.sides.after, &wanted.after, &mut pages.after, &mut unreadable.after),
        ] {
            let is_new = |page: &usize| !pages.contains_key(page) && !unreadable.contains_key(page);
            let new: Vec<usize> = wanted.iter().copied().filter(is_new).collect();
            let (more, not) = side.read_what_can_be(&new);
            pages.extend(more);
            unreadable.extend(not);
        }
        self.watch.work(compare::names(self.sides.before, self.sides.after));
    }

    /// All that a comparison of the whole documents needs.
    fn add_all(&mut self, plan: &Plan<'_>) {
        self.add(plan.to_read());
        self.add(&plan.also_to_read(&self.pages.before, &self.pages.after));
    }

    fn compare(self, plan: &Plan<'_>) -> Compared {
        let compare = || plan.compare(&self.pages.before, &self.pages.after);
        Compared { comparison: catch_unwind(AssertUnwindSafe(compare)).ok(), unreadable: self.unreadable }
    }
}
