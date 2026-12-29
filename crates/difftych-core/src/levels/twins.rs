//! Lines with the same words in type of two sizes on one page.
//!
//! A line of a listing often stands in a diagram beside it too, in smaller type. When both move past other
//! lines, the order lets only one of them have a partner, and by the words alone either could take the place
//! of the other. The size of the type tells which one is which.

use std::collections::{BTreeMap, HashSet};

/// Type that is at most so many times as large as other type has the same size. Where a whole document is
/// set in other sizes, a line in nearly its old size is a line of another kind, and no size is its own.
const SAME_SIZE: f32 = 1.02;
/// Type that is at least so many times as large has clearly another size.
const OTHER_SIZE: f32 = 1.2;
/// A partner is as good as another one if it is worth at least this share of it.
const AS_GOOD: f32 = 0.999;

/// An earlier line and a later one.
type Pair = (usize, usize);

/// Pairs of lines in type of two sizes, of which at least one has a partner as good in its own size.
pub struct Twins {
    /// The sizes of the earlier and of the later lines.
    sizes: [Vec<f32>; 2],
    of_old: BTreeMap<usize, Vec<usize>>,
    of_new: BTreeMap<usize, Vec<usize>>,
}

impl Twins {
    /// Finds these pairs and leaves them out: they are worth nothing afterwards.
    pub fn part(worths: &mut [Vec<f32>], sizes: [Vec<f32>; 2]) -> Self {
        // The best worth in its own size for each line.
        let mut best = sizes.each_ref().map(|sizes| vec![0.0_f32; sizes.len()]);
        let mut twins = Self { sizes, of_old: BTreeMap::new(), of_new: BTreeMap::new() };
        for (i, worths) in worths.iter().enumerate() {
            for (j, worth) in worths.iter().enumerate() {
                if *worth > 0.0 && twins.ratio(i, j) <= SAME_SIZE {
                    best[0][i] = best[0][i].max(*worth);
                    best[1][j] = best[1][j].max(*worth);
                }
            }
        }
        for (i, worths) in worths.iter_mut().enumerate() {
            for (j, worth) in worths.iter_mut().enumerate().filter(|(_, worth)| **worth > 0.0) {
                if twins.ratio(i, j) >= OTHER_SIZE && best[0][i].max(best[1][j]) >= AS_GOOD * *worth {
                    *worth = 0.0;
                    twins.of_old.entry(i).or_default().push(j);
                    twins.of_new.entry(j).or_default().push(i);
                }
            }
        }
        twins
    }

    /// How many times as large the type of one of two lines is as that of the other.
    fn ratio(&self, before: usize, after: usize) -> f32 {
        let (old, new) = (self.sizes[0][before], self.sizes[1][after]);
        old.max(new) / old.min(new)
    }

    /// The pairs that belong to those found: where a line and its partner each have one twin left, these
    /// two are partners too, even if they went past other lines.
    pub fn of(&self, found: &[Pair], may_join: impl Fn(usize, usize) -> bool) -> Vec<Pair> {
        let (mut old, mut new): (HashSet<usize>, HashSet<usize>) = found.iter().copied().unzip();
        let mut others = Vec::new();
        for (i, j) in found {
            let twin = |twins: Option<&Vec<usize>>, taken: &HashSet<usize>| {
                let mut free = twins.into_iter().flatten().copied().filter(|line| !taken.contains(line));
                free.next().filter(|_| free.next().is_none())
            };
            let (before, after) = (twin(self.of_new.get(j), &old), twin(self.of_old.get(i), &new));
            let Some((before, after)) = before.zip(after) else { continue };
            if self.ratio(before, after) <= SAME_SIZE && may_join(before, after) {
                old.insert(before);
                new.insert(after);
                others.push((before, after));
            }
        }
        others
    }
}

#[cfg(test)]
mod tests {
    use super::Twins;

    #[test]
    fn a_line_goes_to_the_equal_one_in_type_of_its_size() {
        // A line of a listing and the same words in a diagram, on both sides.
        let mut worths = vec![vec![0.4, 0.4], vec![0.4, 0.4]];
        Twins::part(&mut worths, [vec![10.0, 6.0], vec![10.0, 6.0]]);
        assert_eq!(worths, [[0.4, 0.0], [0.0, 0.4]]);
    }

    #[test]
    fn a_better_partner_or_the_only_one_may_have_another_size() {
        let mut worths = vec![vec![0.3, 0.5]];
        Twins::part(&mut worths, [vec![10.0], vec![10.0, 6.0]]);
        assert_eq!(worths, [[0.3, 0.5]]);
        let mut worths = vec![vec![0.5]];
        Twins::part(&mut worths, [vec![10.0], vec![6.0]]);
        assert_eq!(worths, [[0.5]]);
        // All type became larger, and what is nearly as large as before is something else.
        let mut worths = vec![vec![0.5, 0.5]];
        Twins::part(&mut worths, [vec![7.8], vec![10.0, 9.1]]);
        assert_eq!(worths, [[0.5, 0.5]]);
    }

    /// The twins of the first lines, which are partners. All lines have the same words.
    fn twins(old: &[f32], new: &[f32]) -> Vec<(usize, usize)> {
        let mut worths = vec![vec![0.4; new.len()]; old.len()];
        Twins::part(&mut worths, [old.to_vec(), new.to_vec()]).of(&[(0, 0)], |_, _| true)
    }

    #[test]
    fn the_twins_of_partners_are_partners() {
        assert_eq!(twins(&[10.0, 6.0], &[10.0, 6.0]), [(1, 1)]);
        // Nobody can tell which of two twins it is.
        assert_eq!(twins(&[10.0, 6.0], &[10.0, 6.0, 6.0]), []);
        // The twins are of two sizes themselves.
        assert_eq!(twins(&[10.0, 6.0], &[10.0, 17.0]), []);
    }

    #[test]
    fn twins_that_have_partners_or_may_not_be_joined_stay_as_they_are() {
        let mut worths = vec![vec![0.4; 2]; 2];
        let twins = Twins::part(&mut worths, [vec![10.0, 6.0], vec![10.0, 6.0]]);
        assert_eq!(twins.of(&[(0, 0), (1, 1)], |_, _| true), []);
        assert_eq!(twins.of(&[(0, 0)], |_, _| false), []);
    }
}
