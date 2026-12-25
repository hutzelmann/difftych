//! Pairs that keep the order of both documents.

/// How well two pages fit, by their positions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub before: usize,
    pub after: usize,
    /// More than 0.
    pub weight: f64,
}

/// The heaviest set of pairs in which both sides only go up, in order. Of equally heavy ones
/// always the same is taken.
pub fn heaviest(fits: &[Fit]) -> Vec<Fit> {
    let mut fits = fits.to_vec();
    // For one earlier page the later pages go down, so that no two of them can follow each other.
    fits.sort_by(|a, b| (a.before, b.after).cmp(&(b.before, a.after)).then(b.weight.total_cmp(&a.weight)));
    let size = fits.iter().map(|fit| fit.after + 1).max().unwrap_or(0);
    let mut best = Heaviest(vec![None; size + 1]);
    let mut previous = Vec::with_capacity(fits.len());
    for (index, fit) in fits.iter().enumerate() {
        let behind = best.up_to(fit.after);
        previous.push(behind.map(|(_, index)| index));
        best.add(fit.after, behind.map_or(0.0, |(weight, _)| weight) + fit.weight, index);
    }
    let last = best.up_to(size).map(|(_, index)| index);
    let mut chain: Vec<Fit> =
        std::iter::successors(last, |index| previous[*index]).map(|index| fits[index]).collect();
    chain.reverse();
    chain
}

/// The heaviest chain that ends before each later page: its weight and its last fit. A binary
/// indexed tree, so that long documents stay fast.
struct Heaviest(Vec<Option<(f64, usize)>>);

impl Heaviest {
    /// The best one that ends at a page below `after`.
    fn up_to(&self, after: usize) -> Option<(f64, usize)> {
        let mut found: Option<(f64, usize)> = None;
        let mut at = after;
        while at > 0 {
            found = heavier(found, self.0[at]);
            at &= at - 1;
        }
        found
    }

    fn add(&mut self, after: usize, weight: f64, index: usize) {
        let mut at = after + 1;
        while at < self.0.len() {
            self.0[at] = heavier(self.0[at], Some((weight, index)));
            at += at & at.wrapping_neg();
        }
    }
}

/// Of equal ones the earlier.
fn heavier(a: Option<(f64, usize)>, b: Option<(f64, usize)>) -> Option<(f64, usize)> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if y.0 > x.0 || (y.0 == x.0 && y.1 < x.1) { y } else { x }),
        (one, other) => one.or(other),
    }
}

/// Between which pairs of a chain a page stands; pages of both sides in one gap can meet without
/// crossing the chain.
pub fn gap(chain: &[Fit], page: usize, side: impl Fn(&Fit) -> usize) -> usize {
    chain.partition_point(|fit| side(fit) < page)
}

#[cfg(test)]
mod tests {
    use super::{Fit, heaviest};

    fn chain(fits: &[(usize, usize, f64)]) -> Vec<(usize, usize)> {
        let fits: Vec<Fit> = fits
            .iter()
            .map(|(before, after, weight)| Fit { before: *before, after: *after, weight: *weight })
            .collect();
        heaviest(&fits).iter().map(|fit| (fit.before, fit.after)).collect()
    }

    #[test]
    fn one_heavy_pair_beats_two_light_ones_that_cross_it() {
        let crossing = |weight| chain(&[(0, 1, 1.0), (1, 0, 1.0), (2, 2, 1.0), (0, 2, weight)]);
        // Two chains weigh the same; the earlier one is taken.
        assert_eq!(crossing(1.5), [(0, 1), (2, 2)]);
        assert_eq!(crossing(2.5), [(0, 2)]);
        assert!(chain(&[]).is_empty());
    }

    #[test]
    fn a_page_is_used_once() {
        let all: Vec<_> = (0..4).flat_map(|i| (0..4).map(move |j| (i, j, 1.0))).collect();
        assert_eq!(chain(&all), [(0, 0), (1, 1), (2, 2), (3, 3)]);
    }

    /// Against all subsets of small random sets.
    #[test]
    fn no_chain_is_heavier() {
        let mut state = 7u64;
        let mut next = |below: u64| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % below
        };
        for _ in 0..300 {
            let fits: Vec<Fit> = (0..9)
                .map(|_| Fit {
                    before: next(5) as usize,
                    after: next(5) as usize,
                    weight: 1.0 + next(6) as f64,
                })
                .collect();
            let weight = |chain: &[Fit]| chain.iter().map(|fit| fit.weight).sum::<f64>();
            let best = (0..1 << fits.len())
                .map(|set: usize| {
                    let mut some: Vec<Fit> =
                        (0..fits.len()).filter(|i| set >> i & 1 == 1).map(|i| fits[i]).collect();
                    some.sort_by_key(|fit| fit.before);
                    let goes_up = some
                        .windows(2)
                        .all(|two| two[0].before < two[1].before && two[0].after < two[1].after);
                    if goes_up { weight(&some) } else { 0.0 }
                })
                .fold(0.0, f64::max);
            let found = heaviest(&fits);
            assert!(found.windows(2).all(|two| two[0].before < two[1].before && two[0].after < two[1].after));
            assert_eq!(weight(&found), best, "{fits:?}");
        }
    }
}
