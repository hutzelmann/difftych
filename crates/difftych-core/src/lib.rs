//! The comparison: matches pages, words and drawings and gives each one of three levels.
//!
//! Pure functions on the page model. Nothing here reads a file or knows a PDF library. A
//! [`Plan`] says which pages have to be read, since equal ones need not be; then it compares them.

mod compare;
mod facts;
mod levels;
mod listing;
mod look;
mod pages;
mod result;

pub use compare::{Overview, Pages, Plan, Rule, Settings};
pub use result::{Comparison, Entry, EntryStatus, Note, PagePair, Region, Run, Sides, Status, Value, Words};

/// How a thing on a page differs from its partner. The order is the order of brightness: where
/// levels overlap, the greater one wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// It looks the same and stands at the same place.
    Unchanged,
    /// It looks the same and stands somewhere else.
    Shifted,
    /// It is new, gone, or looks different.
    Changed,
}

#[cfg(test)]
mod tests {
    use super::Level;

    #[test]
    fn the_brighter_level_is_the_greater_one() {
        assert!(Level::Changed > Level::Shifted && Level::Shifted > Level::Unchanged);
    }
}
