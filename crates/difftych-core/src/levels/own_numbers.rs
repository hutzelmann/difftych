//! Which pages have their own name printed where page numbers stand. A lone number at the edge of a page
//! can only be a page number if other pages have theirs too.

use std::collections::BTreeSet;

use difftych_model::{Document, Page};

use super::noise::parts;
use super::page_words::may_stand_beside;
use super::rows::level_rows;
use crate::compare::Pages;
use crate::pages::{Number, Running, is_outermost, numbers_in};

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
    let words = || page.words.iter().enumerate().filter(|(_, word)| !word.hidden);
    let mut names =
        words().filter(|(index, word)| parts(&word.text).1 == name && is_outermost(page, *index)).peekable();
    if names.peek().is_none() {
        return false;
    }
    let rows = level_rows(words());
    names.any(|(index, _)| {
        let mut row = rows.iter().filter(|row| row.contains(&index)).flatten();
        row.all(|other| *other == index || may_stand_beside(&page.words[*other].text))
    })
}
