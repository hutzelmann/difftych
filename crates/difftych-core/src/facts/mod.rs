//! What differs between two PDFs without a place on a page that could get a mark: links, form fields,
//! bookmarks, metadata, and what the notes of a page tell.

pub mod fields;
pub mod links;
pub mod metadata;
pub mod outline;
mod unmarked;

pub use unmarked::notes;

use std::collections::BTreeSet;

use difftych_model::Target;

/// Which pages belong together, each pair as before and after, from 0.
pub type Partners = BTreeSet<(usize, usize)>;

/// Whether two links or bookmarks lead to the same: the same address, or two versions of one page.
fn reach_the_same(before: &Target, after: &Target, partners: &Partners) -> bool {
    match (before, after) {
        (Target::Page { page: old, .. }, Target::Page { page: new, .. }) => partners.contains(&(*old, *new)),
        _ => before == after,
    }
}

/// The page a target leads to, from 1.
fn page_of(target: &Target) -> Option<usize> {
    match target {
        Target::Page { page, .. } => Some(page + 1),
        _ => None,
    }
}
