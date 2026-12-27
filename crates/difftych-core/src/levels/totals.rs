//! What may change beside a page number without being a change of its own: the number of all pages, as
//! in "1 of 4", and no year or lecture, as in "1/2024".

use std::collections::{HashMap, HashSet};

use super::items::Side;
use super::noise::{parts, text};
use super::page_words::{has_linking_sign, has_unit, is_linking};

/// The page numbers of one document, by the way they are written: "1/4" and "2/4" are both "#/#".
#[derive(Default)]
pub struct Counted {
    /// For each number in the word its value, if it is the same on all pages.
    fixed: HashMap<String, Vec<Option<u64>>>,
    /// Those that stand on more than one page.
    repeated: HashSet<String>,
    /// The greatest page number.
    most: u64,
    pages: u64,
}

impl Counted {
    /// `words` are the page numbers, each with its pattern, and `pages` is how many pages there are.
    pub fn new(words: &[(String, Vec<u64>)], pages: usize) -> Self {
        let mut counted = Self { pages: pages as u64, ..Self::default() };
        for (pattern, values) in words {
            if let Some(fixed) = counted.fixed.get_mut(pattern) {
                let differ = |(fixed, value): (&mut Option<u64>, &u64)| {
                    *fixed = fixed.filter(|fixed| fixed == value);
                };
                fixed.iter_mut().zip(values).for_each(differ);
                counted.repeated.insert(pattern.clone());
            } else {
                counted.fixed.insert(pattern.clone(), values.iter().copied().map(Some).collect());
            }
        }
        let counting = words.iter().filter_map(|(pattern, values)| match values[..] {
            [value] => Some(value),
            _ => {
                let fixed = &counted.fixed[pattern];
                values
                    .iter()
                    .zip(fixed)
                    .filter(|(_, fixed)| fixed.is_none())
                    .map(|(value, _)| *value)
                    .next_back()
            }
        });
        counted.most = counting.max().unwrap_or(0);
        counted
    }

    /// Whether a number may be how many pages there are. Steps of a slide share a number and the last
    /// slide may show none, so it can be less than the pages of the PDF and more than any number printed.
    pub fn is_total(&self, value: u64) -> bool {
        (self.most..=self.pages.max(self.most)).contains(&value)
    }

    fn has_fixed(&self, pattern: &str, index: usize) -> bool {
        self.fixed.get(pattern).is_none_or(|fixed| fixed.get(index).is_some_and(Option::is_some))
    }
}

/// A part of a page number or of the name of a page, before and after.
pub struct Part {
    pub is_same: bool,
    /// Whether it is the same on all pages of both documents, such as a year or a lecture.
    pub is_fixed: bool,
    /// Whether it may count: a part that is fixed as the number of all pages, any other with the pages.
    pub may_count: bool,
}

/// Whether two page numbers or names differ only in what counts. A fixed part may only be the number of
/// all pages, which stands behind one that is not fixed. If the numbers of this form stand on one page
/// alone, or have one part, nothing tells what is fixed.
pub fn only_counting(is_repeated: bool, parts: &[Part]) -> bool {
    if parts.len() < 2 || !is_repeated {
        return true;
    }
    let first = parts.iter().position(|part| !part.is_fixed).unwrap_or(parts.len());
    let is_behind = |index: usize| first < index;
    parts
        .iter()
        .enumerate()
        .all(|(index, part)| part.is_same || part.may_count && (!part.is_fixed || is_behind(index)))
}

/// Whether only the page number and the number of all pages differ in two words of one pattern. What is
/// the same on all pages, such as a year or the number of a lecture, must be the same in both documents.
pub fn only_counts(
    (old, new): (&Counted, &Counted),
    pattern: &str,
    (before, after): (&[u64], &[u64]),
) -> bool {
    let part = |(index, (from, to)): (usize, (&u64, &u64))| {
        let is_fixed = old.has_fixed(pattern, index) && new.has_fixed(pattern, index);
        let may_count = !is_fixed || old.is_total(*from) && new.is_total(*to);
        Part { is_same: from == to, is_fixed, may_count }
    };
    let parts: Vec<Part> = before.iter().zip(after).enumerate().map(part).collect();
    only_counting(old.repeated.contains(pattern) || new.repeated.contains(pattern), &parts)
}

/// Whether a number follows the page number in its line, linked to it as in "1 of 4", "1 / 4" or "1 (4)".
/// `is_number` tells the page numbers.
pub fn is_linked(side: &Side<'_>, item: usize, is_number: impl Fn(usize) -> bool) -> bool {
    let place = side.items[item].place;
    let own = parts(text(side, item));
    let next = place.next.filter(|next| !side.items[*next].place.starts_line);
    let beside = next.map_or("", |next| parts(text(side, next)).0);
    if [own.0, own.2, beside].iter().any(|signs| has_unit(signs)) {
        return false;
    }
    let mut is_linked = has_linking_sign(own.0);
    let mut at = item;
    while let Some(previous) = side.items[at].place.previous.filter(|_| !side.items[at].place.starts_line) {
        let word = text(side, previous);
        if is_number(previous) {
            return is_linked || has_linking_sign(parts(word).2);
        }
        let (signs, letters, _) = parts(word);
        if letters.is_empty() {
            is_linked |= has_linking_sign(signs);
        } else if is_linking(letters) {
            is_linked = true;
        } else {
            return false;
        }
        at = previous;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{Counted, Part, only_counting, only_counts};

    fn counted(pages: usize, words: &[[u64; 2]]) -> Counted {
        let words: Vec<_> = words.iter().map(|values| ("#/#".to_owned(), values.to_vec())).collect();
        Counted::new(&words, pages)
    }

    fn may(old: &Counted, new: &Counted, before: [u64; 2], after: [u64; 2]) -> bool {
        only_counts((old, new), "#/#", (&before, &after))
    }

    #[test]
    fn a_year_beside_the_page_number_must_stay() {
        let (old, new) = (counted(2, &[[1, 2024], [2, 2024]]), counted(2, &[[1, 2025], [2, 2025]]));
        assert!(!may(&old, &new, [1, 2024], [1, 2025]));
        assert!(may(&old, &old, [1, 2024], [2, 2024]));
    }

    #[test]
    fn the_number_of_all_slides_may_change() {
        // Three slides on five pages, and the last one shows no number.
        let old = counted(5, &[[1, 3], [1, 3], [2, 3]]);
        let new = counted(6, &[[1, 4], [1, 4], [2, 4], [3, 4]]);
        assert!(may(&old, &new, [1, 3], [1, 4]));
    }

    #[test]
    fn only_a_chapter_that_goes_up_in_the_document_may_change() {
        let (one, other) = (counted(2, &[[1, 1], [1, 2]]), counted(2, &[[2, 1], [2, 2]]));
        assert!(!may(&one, &other, [1, 1], [2, 1]), "the same on all pages, though there are two pages");
        let two = counted(3, &[[1, 1], [2, 1], [2, 2]]);
        assert!(may(&one, &two, [1, 1], [2, 1]));
    }

    #[test]
    fn a_fixed_part_counts_only_behind_one_that_is_not_fixed() {
        // Both could be the number of all pages: "1/4" to "1/5" is one, "4/1" to "5/1" is a lecture.
        let page = || Part { is_same: true, is_fixed: false, may_count: true };
        let all = || Part { is_same: false, is_fixed: true, may_count: true };
        assert!(only_counting(true, &[page(), all()]));
        assert!(!only_counting(true, &[all(), page()]));
        assert!(!only_counting(true, &[all(), all()]), "no part is a page");
        assert!(only_counting(false, &[all(), page()]), "one page alone does not tell what is fixed");
    }
}
