//! The best way to join two sequences without changing the order in either of them.

/// Pairs with the greatest sum of `worth`, which is 0 for two things that do not belong together.
pub fn align(old: usize, new: usize, worth: impl Fn(usize, usize) -> f32) -> Vec<(usize, usize)> {
    let worths: Vec<Vec<f32>> = (0..old).map(|i| (0..new).map(|j| worth(i, j)).collect()).collect();
    align_rows(&worths)
}

/// The same for worths that are known already, a row for each thing of the first sequence.
pub fn align_rows(worths: &[Vec<f32>]) -> Vec<(usize, usize)> {
    let (old, new) = (worths.len(), worths.first().map_or(0, Vec::len));
    let mut best = vec![vec![0.0_f32; new + 1]; old + 1];
    for i in (0..old).rev() {
        for j in (0..new).rev() {
            let apart = best[i + 1][j].max(best[i][j + 1]);
            best[i][j] = apart.max(worths[i][j] + best[i + 1][j + 1]);
        }
    }
    let (mut i, mut j, mut found) = (0, 0, Vec::new());
    while i < old && j < new {
        if worths[i][j] > 0.0 && best[i][j] <= worths[i][j] + best[i + 1][j + 1] {
            found.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if best[i + 1][j] >= best[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::align;

    #[test]
    fn the_greatest_sum_wins_over_the_first_pair() {
        let worth = [[0.4, 0.0, 0.0], [0.5, 0.9, 0.0], [0.0, 0.5, 0.9]];
        assert_eq!(align(3, 3, |i, j| worth[i][j]), [(0, 0), (1, 1), (2, 2)]);
        let shifted = [[0.2, 1.0, 0.0], [0.0, 0.2, 1.0]];
        assert_eq!(align(2, 3, |i, j| shifted[i][j]), [(0, 1), (1, 2)]);
    }

    #[test]
    fn what_is_worth_nothing_is_not_joined() {
        assert!(align(2, 2, |_, _| 0.0).is_empty());
        assert!(align(0, 2, |_, _| 1.0).is_empty());
    }
}
