//! Which pages have their own name printed where page numbers stand. A lone number at the edge of a page
//! can only be a page number if other pages have theirs too.

use std::collections::BTreeSet;

use difftych_model::{Document, Page};

use super::noise::parts;
use super::page_numbers::BESIDE;
use crate::compare::Pages;
use crate::pages::{Number, Running, is_outermost, numbers_in};

/// Words on one line may differ by so much in height, in pt.
const LINE: f32 = 1.0;

/// The pages that have their own name in the header or footer or as the outermost line, from 0.
/// `pages` are all that were read, since those that look the same tell it too.
pub fn printing(document: &Document, pages: &Pages, running: &Running) -> BTreeSet<usize> {
    let has_name = |(number, page): &(&usize, &Page)| {
        let Some(name) = document.pages.get(**number).and_then(|page| page.label.as_deref()) else {
            return false;
        };
        let own = numbers_in(name).1;
        // The footer may have more in the same word, as in "3/12".
        let counts = |number: &Number| number.counts && own.iter().all(|value| number.values.contains(value));
        !own.is_empty() && (is_at_edge(page, name) || running.numbers(page).iter().any(counts))
    };
    pages.iter().filter(has_name).map(|(number, _)| *number).collect()
}

/// Whether a name is alone in the outermost line, or with a word such as "page".
fn is_at_edge(page: &Page, name: &str) -> bool {
    let is_beside = |text: &str| {
        let word = parts(text).1.to_lowercase();
        !word.contains(char::is_alphabetic) || BESIDE.contains(&word.as_str())
    };
    page.words.iter().enumerate().any(|(index, word)| {
        let is_name = !word.hidden && parts(&word.text).1 == name && is_outermost(page, index);
        is_name
            && page.words.iter().enumerate().all(|(other, beside)| {
                let is_elsewhere = other == index || (beside.origin.y - word.origin.y).abs() > LINE;
                is_elsewhere || beside.hidden || is_beside(&beside.text)
            })
    })
}
