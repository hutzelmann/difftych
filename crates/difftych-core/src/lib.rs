//! The comparison: matches pages, words and drawings and gives each one of three levels.
//!
//! Pure functions on the page model. Nothing here reads a file or knows a PDF library.

/// How a thing on a page differs from its partner. The order is the order of brightness: where
/// levels overlap, the greater one wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
