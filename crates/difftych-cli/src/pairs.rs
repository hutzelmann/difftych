//! The pages the caller says belong together.

use std::fmt;

/// One `--pair`: some pages of the earlier document and as many of the later one, in turn. Pages from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pairs {
    pub before: Range,
    pub after: Range,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    first: usize,
    pub last: usize,
}

impl Pairs {
    pub fn read(text: &str) -> Result<Self, String> {
        let ranges = text.split_once(':').and_then(|(before, after)| Some([range(before)?, range(after)?]));
        let [before, after] = ranges.ok_or("not two pages such as 3:5, or two ranges such as 3-7:5-9")?;
        for range in [before, after] {
            if range.first > range.last {
                return Err(format!("{range} counts down"));
            }
        }
        if before.last - before.first != after.last - after.first {
            return Err("both ranges must have as many pages".into());
        }
        Ok(Self { before, after })
    }

    /// Each pair, before and after. A range may be long, so ask first whether its last page exists.
    pub fn each(self) -> impl Iterator<Item = [usize; 2]> {
        (self.before.first..=self.before.last)
            .zip(self.after.first..=self.after.last)
            .map(|(before, after)| [before, after])
    }
}

fn range(text: &str) -> Option<Range> {
    let page = |text: &str| crate::page(text).ok();
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    Some(Range { first: page(first)?, last: page(last)? })
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { first, last } = self;
        if first == last { write!(f, "{first}") } else { write!(f, "{first}-{last}") }
    }
}

impl fmt::Display for Pairs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.before, self.after)
    }
}

#[cfg(test)]
mod tests {
    use super::Pairs;

    #[test]
    fn a_range_names_its_pages_in_turn() {
        let each = |text| Pairs::read(text).map(|pairs| pairs.each().collect::<Vec<_>>());
        assert_eq!(each("3:5"), Ok(vec![[3, 5]]));
        assert_eq!(each("3-5:7-9"), Ok(vec![[3, 7], [4, 8], [5, 9]]));
        assert_eq!(each("3-3:7"), Ok(vec![[3, 7]]));
        assert_eq!(Pairs::read("3-5:7-9").unwrap().to_string(), "3-5:7-9");
    }

    #[test]
    fn what_is_no_range_has_a_reason() {
        let reason = |text| Pairs::read(text).unwrap_err();
        for text in ["", "3", "3-5", "3:x", "0:1", "0-1:1-2", "3-:5", "-3:5", "1-2-3:1-3", "1:2:3"] {
            assert!(reason(text).starts_with("not two pages"), "{text}");
        }
        assert_eq!(reason("3-7:9-5"), "9-5 counts down");
        assert_eq!(reason("3-7:5-8"), "both ranges must have as many pages");
        // The number of pages must not be too large to count.
        assert!(Pairs::read(&format!("1-{0}:1-{0}", usize::MAX)).is_ok());
    }
}
