//! Which pages belong together, for the rules that ask for pages other than their own.
//!
//! When only the pairs the caller named are wanted, few pages are read, and then this is not known of most
//! of them. A rule that asks for one of these must not guess. So it is noted that something is lacking, and
//! the whole documents are compared after all.

use std::cell::Cell;
use std::collections::BTreeSet;

use crate::result::Sides;

/// A page of the earlier and one of the later document, from 0.
type Pair = (usize, usize);

/// The pages of which something is known when only a part of them was read.
pub struct Part {
    named: Sides<BTreeSet<usize>>,
    /// The named pairs and those that look equal.
    sure: BTreeSet<Pair>,
    is_lacking: Cell<bool>,
}

impl Part {
    pub fn new(named: &[[usize; 2]], equal: Vec<Pair>) -> Self {
        let side = |side: usize| named.iter().map(|pair| pair[side]).collect();
        let sure = named.iter().map(|[before, after]| (*before, *after)).chain(equal).collect();
        Self { named: Sides { before: side(0), after: side(1) }, sure, is_lacking: Cell::new(false) }
    }

    /// Whether a named page may look otherwise once all pages are read.
    pub fn is_lacking(&self) -> bool {
        self.is_lacking.get()
    }

    /// Other pages are only there to tell what stands on many of them.
    fn is_named(&self, (before, after): Pair) -> bool {
        self.named.before.contains(&before) || self.named.after.contains(&after)
    }
}

pub struct Belong<'a> {
    pub all: &'a BTreeSet<Pair>,
    /// Given when only some pages were read.
    pub part: Option<&'a Part>,
}

impl Belong<'_> {
    /// Whether two pages belong together, which something on the pages `own` depends on.
    pub fn together(&self, own: Pair, pages: Pair) -> bool {
        match self.part.filter(|part| part.is_named(own) && !part.sure.contains(&pages)) {
            Some(part) => {
                part.is_lacking.set(true);
                false
            }
            None => self.all.contains(&pages),
        }
    }

    /// Something on the pages `own` depends on what stands on any other page.
    pub fn ask_all(&self, own: Pair) {
        if let Some(part) = self.part.filter(|part| part.is_named(own)) {
            part.is_lacking.set(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Belong, Part};

    #[test]
    fn only_a_named_page_that_asks_for_an_unknown_one_lacks_something() {
        let all = BTreeSet::from([(1, 1), (4, 5), (7, 7)]);
        let asked = |own, pages| {
            let part = Part::new(&[[4, 5]], vec![(1, 1)]);
            let answer = Belong { all: &all, part: Some(&part) }.together(own, pages);
            (answer, part.is_lacking())
        };
        assert_eq!(asked((4, 5), (4, 5)), (true, false));
        assert_eq!(asked((4, 5), (1, 1)), (true, false));
        assert_eq!(asked((4, 5), (7, 7)), (false, true), "that they met is no more than a guess");
        assert_eq!(asked((7, 7), (7, 7)), (true, false));
        assert!(Belong { all: &all, part: None }.together((4, 5), (7, 7)));
    }
}
