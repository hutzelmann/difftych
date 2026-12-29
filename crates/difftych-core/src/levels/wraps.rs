//! Finds partners for words at the start of a line in a narrow box that another box stands close beside.
//!
//! Where the gap between two boxes is as narrow as one between words, their lines read as one, and a text
//! seems to go on in the other box. The other document tells where it does: there the words beside each other
//! stand in two lines and do not follow each other. Then the text goes on below, at the left edge of its box.

use std::iter::successors;

use super::items::Side;
use super::links::{Link, Links};

/// The next line of a text is at least and at most so far below, in em.
const BELOW: [f32; 2] = [0.4, 2.2];
/// The lines of a box start at one place within so much, in pt.
const FLUSH: f32 = 1.0;

pub fn fill(links: &mut Links<'_, '_>) {
    for before in 0..links.before().len() {
        let mut last = before;
        while let Some((old, new)) = next(links, last) {
            links.join(old, new);
            last = old;
        }
    }
}

/// The free words behind an earlier word and its partner, if they are the same and one of them starts a line
/// of a box.
fn next(links: &Links<'_, '_>, before: usize) -> Option<(usize, usize)> {
    let (old, new) = (links.sides.before, links.sides.after);
    let after = links.before()[before].filter(|_| old.items[before].is_word())?.item;
    links.after()[after].filter(|back| back.item == before)?;
    let below = [below((old, links.before()), new, before), below((new, links.after()), old, after)];
    if below == [None, None] {
        return None;
    }
    let i = below[0].or(old.items[before].place.next)?;
    let j = below[1].or(new.items[after].place.next)?;
    // A bullet starts a text and never goes on with one.
    let is_text = old.word(i).is_some_and(|word| word.text.contains(char::is_alphanumeric));
    let is_same = is_text && old.items[i].key == new.items[j].key && links.is_free(i, j);
    // Where words only went from between two others, these are neighbours now and still one text.
    let is_between =
        || goes_on((old, links.before()), i, (new, after)) || goes_on((new, links.after()), j, (old, before));
    (is_same && !is_between()).then_some((i, j))
}

/// Whether the words without a partner from `word` on end where the text of the other document goes on behind
/// its word `last`.
fn goes_on(
    (side, links): (&Side<'_>, &[Option<Link>]),
    word: usize,
    (other, last): (&Side<'_>, usize),
) -> bool {
    let end = successors(Some(word), |word| side.items[*word].place.next).find_map(|word| links[word]);
    end.is_some_and(|end| other.items[last].place.next == Some(end.item))
}

/// The word with which a text goes on in the next line of its box, if another box stands beside it and the
/// word is the last one of its line there.
fn below((side, links): (&Side<'_>, &[Option<Link>]), other: &Side<'_>, word: usize) -> Option<usize> {
    let previous = |word: usize| {
        let place = side.items[word].place;
        place.previous.filter(|_| !place.starts_line)
    };
    // Whether a word belongs to another box than the one before it.
    let is_cut = |word: usize| {
        let partner = |word: usize| links[word].map(|link| link.item);
        let Some((last, next)) = previous(word).and_then(partner).zip(partner(word)) else { return false };
        let far = (other.items[last].at.y - other.items[next].at.y).abs();
        let size = other.word(last).map_or(0.0, |word| word.size);
        far >= BELOW[0] * size && other.items[next].place.previous != Some(last)
    };
    let next = side.items[word].place.next.filter(|next| !side.items[*next].place.starts_line);
    if next.is_some_and(|next| !is_cut(next)) {
        return None;
    }
    let first = successors(Some(word), |word| previous(*word).filter(|_| !is_cut(*word))).last()?;
    if next.is_none() && previous(first).is_none() {
        return None;
    }
    let (start, size) = (side.items[first].at, side.word(first)?.size);
    let down = |word: &usize| side.items[*word].at.y - start.y;
    let is_below = |word: &usize| {
        side.items[*word].is_word()
            && (side.items[*word].at.x - start.x).abs() <= FLUSH
            && (BELOW[0] * size..=BELOW[1] * size).contains(&down(word))
    };
    side.on(side.items[word].page).filter(is_below).min_by(|a, b| down(a).total_cmp(&down(b)))
}
