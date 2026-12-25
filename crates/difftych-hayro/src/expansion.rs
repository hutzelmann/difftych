//! Tells before a page is read whether that ends in sensible time.
//!
//! hayro shows a form anew each time it is used, and a mask at each new place. In a broken PDF
//! where these hold each other that may never end, and hayro neither stops nor tells of forms that
//! draw nothing. So this adds up how much content there is when every form stands written out.

/// The most there may be, in bytes, beside [`REPEATED`]. The largest of 8,700 pages at hand
/// came to 1,120,000.
const MOST: f64 = 1e7;
/// All contents together may be repeated so many times. A plot with a form for each of its 100,000
/// points says little for each of them itself.
const REPEATED: f64 = 32.0;
/// Showing a form takes as long as so many bytes, even when it is empty.
const SHOW: f64 = 200.0;
/// hayro shows nothing below this depth.
const DEEPEST: usize = 50;

/// A content with the resources it uses: a page, a form, a mask, a cell of a pattern or a glyph.
#[derive(Default)]
pub(crate) struct Part {
    pub(crate) length: usize,
    /// Forms and masks by their place in the list of parts, and how often each is shown.
    pub(crate) shows: Vec<(usize, usize)>,
    /// It is read once by itself and not each time it is shown.
    pub(crate) by_itself: bool,
}

/// Whether the parts of a page can be read in sensible time. This does not depend on how fast the
/// computer is.
pub(crate) fn is_bearable(parts: &[Part]) -> bool {
    let mut efforts = vec![0.0; parts.len()];
    for _ in 0..=DEEPEST {
        let effort = |part: &Part| {
            let shown: f64 = part.shows.iter().map(|(shown, times)| *times as f64 * efforts[*shown]).sum();
            SHOW + part.length as f64 + shown
        };
        let deeper: Vec<f64> = parts.iter().map(effort).collect();
        // Without circles this comes after as many rounds as there are levels.
        if deeper == efforts {
            break;
        }
        efforts = deeper;
    }
    let all: f64 =
        parts.iter().zip(&efforts).filter(|(part, _)| part.by_itself).map(|(_, effort)| effort).sum();
    let written: f64 = parts.iter().map(|part| part.length as f64).sum();
    all <= MOST + REPEATED * written
}

#[cfg(test)]
mod tests {
    use super::{Part, is_bearable};

    fn page(shows: &[(usize, usize)]) -> Part {
        Part { length: 100, shows: shows.to_vec(), by_itself: true }
    }

    fn form(length: usize, shows: &[(usize, usize)]) -> Part {
        Part { length, shows: shows.to_vec(), by_itself: false }
    }

    #[test]
    fn what_is_repeated_in_what_is_repeated_soon_is_too_much() {
        let levels = |count: usize, times: usize| {
            let next = |i| if i < count { vec![(i + 1, times)] } else { Vec::new() };
            let forms = (1..=count).map(|i| form(50, &next(i)));
            is_bearable(&std::iter::once(page(&[(1, 1)])).chain(forms).collect::<Vec<_>>())
        };
        assert!(levels(4, 8));
        assert!(!levels(8, 8));
        assert!(levels(45, 1));
        assert!(!levels(45, 2));
    }

    #[test]
    fn a_circle_is_left_after_some_rounds() {
        let circle = |times| is_bearable(&[page(&[(1, 1)]), form(0, &[(2, times)]), form(0, &[(1, times)])]);
        assert!(circle(1));
        assert!(!circle(2));
    }

    #[test]
    fn a_long_content_and_many_small_forms_are_fine() {
        assert!(is_bearable(&[page(&[(1, 1)]), form(500_000_000, &[])]));
        let plot = Part { length: 200_000 * 30, ..page(&[(1, 200_000)]) };
        assert!(is_bearable(&[plot, form(450, &[])]));
    }
}
