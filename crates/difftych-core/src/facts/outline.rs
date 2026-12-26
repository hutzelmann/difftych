//! Bookmarks, compared by their titles and the pages they lead to.

use difftych_model::Bookmark;

use super::{Partners, page_of, reach_the_same};
use crate::levels::align;
use crate::result::{Entry, EntryStatus, Sides};

/// Longer lists are compared without looking for renamed bookmarks, in pairs of bookmarks.
const MOST: usize = 4_000_000;

pub fn compare(before: &[Bookmark], after: &[Bookmark], partners: &Partners) -> Vec<Entry> {
    let same_title = |a: &Bookmark, b: &Bookmark| a.title == b.title;
    let same_page = |a: &Bookmark, b: &Bookmark| reach_the_same(&a.target, &b.target, partners);
    let is_same = |(a, b): (&Bookmark, &Bookmark)| same_title(a, b) && same_page(a, b);
    let first = before.iter().zip(after).take_while(|pair| is_same(*pair)).count();
    let (before, after) = (&before[first..], &after[first..]);
    let last = before.iter().rev().zip(after.iter().rev()).take_while(|pair| is_same(*pair)).count();
    let (before, after) = (&before[..before.len() - last], &after[..after.len() - last]);
    let worth = |i: usize, j: usize| {
        let (old, new) = (&before[i], &after[j]);
        match (same_title(old, new), same_page(old, new)) {
            (true, true) => 5.0,
            (true, false) => 2.0,
            // A new name for a bookmark on the same level.
            (false, true) if old.depth == new.depth => 1.0,
            _ => 0.0,
        }
    };
    let joined = if before.len().saturating_mul(after.len()) > MOST {
        Vec::new()
    } else {
        align(before.len(), after.len(), worth)
    };
    let mut free = Sides { before: vec![true; before.len()], after: vec![true; after.len()] };
    let mut found: Vec<((usize, usize), Entry)> = Vec::new();
    for (i, j) in joined {
        (free.before[i], free.after[j]) = (false, false);
        if !is_same((&before[i], &after[j])) {
            found.push(((j, 0), entry(Some(&before[i]), Some(&after[j]))));
        }
    }
    // A chapter that moved took its bookmark along.
    for (i, old) in before.iter().enumerate().filter(|(i, _)| free.before[*i]).collect::<Vec<_>>() {
        if let Some(j) = (0..after.len()).find(|j| free.after[*j] && is_same((old, &after[*j]))) {
            (free.before[i], free.after[j]) = (false, false);
        }
    }
    let added = after.iter().enumerate().filter(|(j, _)| free.after[*j]);
    found.extend(added.map(|(j, new)| ((j, 0), entry(None, Some(new)))));
    let removed = before.iter().enumerate().filter(|(i, _)| free.before[*i]);
    found.extend(removed.map(|(i, old)| ((i, 1), entry(Some(old), None))));
    found.sort_by_key(|(place, _)| *place);
    found.into_iter().map(|(_, entry)| entry).collect()
}

fn entry(before: Option<&Bookmark>, after: Option<&Bookmark>) -> Entry {
    let status = match (before, after) {
        (None, _) => EntryStatus::Added,
        (_, None) => EntryStatus::Removed,
        _ => EntryStatus::Changed,
    };
    let page = |side: Option<&Bookmark>| side.and_then(|bookmark| page_of(&bookmark.target));
    let title = |side: Option<&Bookmark>| side.map(|bookmark| bookmark.title.clone());
    Entry {
        status: Some(status),
        field: None,
        text: None,
        page: Some(Sides { before: page(before), after: page(after) }),
        before: title(before),
        after: title(after),
    }
}

#[cfg(test)]
mod tests {
    use super::compare;
    use crate::result::EntryStatus::{Added, Changed, Removed};
    use difftych_model::{Bookmark, Target};

    fn list(entries: &[(&str, usize)]) -> Vec<Bookmark> {
        let bookmark = |(title, page): &(&str, usize)| Bookmark {
            title: (*title).into(),
            depth: 0,
            target: Target::Page { page: *page, at: None, name: None },
        };
        entries.iter().map(bookmark).collect()
    }

    #[test]
    fn bookmarks_go_with_their_pages() {
        let old = list(&[("Seeds", 0), ("Water", 1), ("Light", 2), ("Soil", 3)]);
        // A page is put in front, "Soil" goes before "Light", and "Water" has another name.
        let new = list(&[("Start", 0), ("Seeds", 1), ("Rain", 2), ("Soil", 3), ("Light", 4)]);
        let partners = [(0, 1), (1, 2), (2, 4), (3, 3)].into();
        let found: Vec<_> = compare(&old, &new, &partners)
            .into_iter()
            .map(|entry| (entry.status.unwrap(), entry.before, entry.after))
            .collect();
        let text = |text: &str| Some(text.to_owned());
        assert_eq!(found, [(Added, None, text("Start")), (Changed, text("Water"), text("Rain"))]);
    }

    #[test]
    fn a_bookmark_that_leads_elsewhere_or_is_gone_is_listed() {
        let (old, new) = (list(&[("Seeds", 0), ("Water", 1)]), list(&[("Seeds", 1)]));
        let found = compare(&old, &new, &[(0, 0), (1, 1)].into());
        assert_eq!(found.iter().map(|entry| entry.status.unwrap()).collect::<Vec<_>>(), [Changed, Removed]);
        let page = found[0].page.unwrap();
        assert_eq!((page.before, page.after), (Some(1), Some(2)));
    }
}
