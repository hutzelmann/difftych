//! Boxes on a page, in pt from the top left, and how much of one lies in others.

use serde::Deserialize;

/// Left, top, right, bottom.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Rect(pub f64, pub f64, pub f64, pub f64);

/// Points per side of the grid a box is sampled with.
const GRID: usize = 24;

impl Rect {
    /// The box with `by` more on every side.
    pub fn grown(self, by: f64) -> Self {
        Self(self.0 - by, self.1 - by, self.2 + by, self.3 + by)
    }

    pub fn contains(self, (x, y): (f64, f64)) -> bool {
        self.0 <= x && x <= self.2 && self.1 <= y && y <= self.3
    }

    pub fn is_ordered(self) -> bool {
        self.0 <= self.2 && self.1 <= self.3
    }

    /// Points spread evenly over the box; a line has points along it.
    fn points(self) -> impl Iterator<Item = (f64, f64)> {
        let at = |from: f64, to: f64, i: usize| from + (to - from) * (i as f64 + 0.5) / GRID as f64;
        (0..GRID * GRID).map(move |i| (at(self.0, self.2, i % GRID), at(self.1, self.3, i / GRID)))
    }

    /// The share of the box, 0 to 1, whose points fulfil `test`.
    pub fn share(self, test: impl Fn((f64, f64)) -> bool) -> f64 {
        self.points().filter(|point| test(*point)).count() as f64 / (GRID * GRID) as f64
    }
}

impl std::fmt::Display for Rect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{:.1}, {:.1}, {:.1}, {:.1}]", self.0, self.1, self.2, self.3)
    }
}

/// How marks lie along one side of a box, as shares of its length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// The share that has a mark somewhere.
    pub marked: f64,
    /// The longest piece without any mark.
    pub gap: f64,
}

/// Looks along the side `from..to` at marks that lie within it.
pub fn reach((from, to): (f64, f64), mut marks: Vec<(f64, f64)>) -> Reach {
    let length = to - from;
    if length <= 0.0 {
        return Reach { marked: 1.0, gap: 0.0 };
    }
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut end, mut open, mut gap) = (from, 0.0, 0.0f64);
    for (start, stop) in marks.into_iter().chain([(to, to)]) {
        open += (start - end).max(0.0);
        gap = gap.max(start - end);
        end = end.max(stop);
    }
    Reach { marked: 1.0 - open / length, gap: gap / length }
}

#[cfg(test)]
mod tests {
    use super::{Reach, Rect, reach};

    #[test]
    fn marks_along_a_side() {
        let marks = vec![(6.0, 7.0), (0.0, 2.0), (1.0, 4.0)];
        assert_eq!(reach((0.0, 10.0), marks), Reach { marked: 0.5, gap: 0.3 });
        assert_eq!(reach((0.0, 10.0), vec![]), Reach { marked: 0.0, gap: 1.0 });
        assert_eq!(reach((3.0, 3.0), vec![]), Reach { marked: 1.0, gap: 0.0 });
    }

    #[test]
    fn half_of_a_box_and_all_of_a_line() {
        let left = Rect(0.0, 0.0, 5.0, 10.0);
        assert_eq!(Rect(0.0, 0.0, 10.0, 10.0).share(|p| left.contains(p)), 0.5);
        assert_eq!(Rect(1.0, 3.0, 4.0, 3.0).share(|p| left.contains(p)), 1.0);
    }
}
