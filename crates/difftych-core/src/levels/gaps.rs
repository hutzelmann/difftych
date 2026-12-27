//! Finds partners between words that already have one: a word that stayed while all around it were
//! replaced, and words that a hyphen divides on one side only.

use super::align::align;
use super::items::Side;
use super::links::{Link, Links, apart};
use super::signs;
use difftych_model::{Content, Point};

/// Longer gaps have changed as a whole.
const LONGEST: usize = 200;
/// The words two gaps share join them if they are at least one in so many of the shorter one.
const SHARED: usize = 3;

pub fn fill(links: &mut Links<'_, '_>) {
    for first in 0..links.before().len() {
        let item = &links.sides.before.items[first];
        let starts = item.is_word()
            && links.before()[first].is_none()
            && item.place.previous.is_none_or(|previous| links.before()[previous].is_some());
        if !starts {
            continue;
        }
        let mut old = run(links.sides.before, first, |i| links.before()[i].is_none());
        let mut new = opposite(links, &old);
        if new.is_empty() || old.len() > LONGEST || new.len() > LONGEST {
            continue;
        }
        signs::join(links, &old, &new);
        old.retain(|i| links.before()[*i].is_none());
        new.retain(|i| links.after()[*i].is_none());
        let common = longest_common(links, &old, &new);
        // Two sentences share a word or two without being versions of each other.
        if SHARED * common.len() >= old.len().min(new.len()) {
            common.into_iter().for_each(|(before, after)| links.join(before, after));
        }
        divided(links, &old, &new);
    }
}

/// `first` and what follows it in the text, as long as `free`.
fn run(side: &Side<'_>, first: usize, free: impl Fn(usize) -> bool) -> Vec<usize> {
    let next = |i: &usize| side.items[*i].place.next.filter(|next| free(*next));
    std::iter::successors(Some(first), next).collect()
}

/// The free later words between the partners of the words around a gap.
fn opposite(links: &Links<'_, '_>, old: &[usize]) -> Vec<usize> {
    let (before, after) = (links.sides.before, links.sides.after);
    let free = |i: usize| links.after()[i].is_none();
    let partner = |i: usize| links.before()[i].map(|link| link.item);
    let previous = before.items[old[0]].place.previous.and_then(partner);
    if let Some(next) = previous.and_then(|i| after.items[i].place.next).filter(|i| free(*i)) {
        return run(after, next, free);
    }
    let next = before.items[old[old.len() - 1]].place.next.and_then(partner);
    let Some(last) = next.and_then(|i| after.items[i].place.previous).filter(|i| free(*i)) else {
        return Vec::new();
    };
    let back = |i: &usize| after.items[*i].place.previous.filter(|i| free(*i));
    let mut run: Vec<usize> = std::iter::successors(Some(last), back).collect();
    run.reverse();
    run
}

fn longest_common(links: &Links<'_, '_>, old: &[usize], new: &[usize]) -> Vec<(usize, usize)> {
    let items = (&links.sides.before.items, &links.sides.after.items);
    // The numbers in front of rows are counted anew, so they may go on to the next row.
    let is_number = |i: usize| {
        let word = links.sides.before.word(i);
        word.is_some_and(|word| !word.text.contains(char::is_alphabetic))
    };
    let same = |i: usize, j: usize| {
        let (old, new) = (old[i], new[j]);
        items.0[old].key == items.1[new].key && (is_number(old) || links.is_free(old, new))
    };
    let found = align(old.len(), new.len(), |i, j| if same(i, j) { 1.0 } else { 0.0 });
    found.into_iter().map(|(i, j)| (old[i], new[j])).collect()
}

/// Joins a word with its two parts when the end of a line divides it on one side, or elsewhere.
fn divided(links: &mut Links<'_, '_>, old: &[usize], new: &[usize]) {
    let (before, after) = (links.sides.before, links.sides.after);
    let free = |found: &[Option<Link>], run: &[usize]| -> Vec<usize> {
        run.iter().copied().filter(|i| found[*i].is_none()).collect()
    };
    let old = forms(before, &free(links.before(), old));
    let new = forms(after, &free(links.after(), new));
    let mut used: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for (text, whole, parts) in &old {
        let partner = new.iter().find(|(other, same, others)| {
            // At least one side must be divided, or the words would have met by their text.
            (whole.is_none() || same.is_none())
                && (text == other)
                && !others.iter().any(|part| used[1].contains(part))
        });
        let Some((_, _, others)) = partner.filter(|_| !parts.iter().any(|part| used[0].contains(part)))
        else {
            continue;
        };
        join_parts(links, parts, others);
        used[0].extend(parts);
        used[1].extend(others);
    }
}

/// The text of a word without a hyphen that divides it, the item if it is whole, and its parts.
type Form = (String, Option<usize>, Vec<usize>);

fn forms(side: &Side<'_>, run: &[usize]) -> Vec<Form> {
    let text = |i: usize| side.word(i).map_or("", |word| word.text.as_str());
    let mut forms = Vec::new();
    for item in run {
        forms.push((text(*item).to_owned(), Some(*item), vec![*item]));
        let Some(next) = side.items[*item].place.next.filter(|next| run.contains(next)) else { continue };
        let starts = side.items[next].place.starts_line && text(next).starts_with(char::is_lowercase);
        let stem = text(*item).strip_suffix(['-', '\u{ad}', '\u{2010}']);
        if let Some(stem) = stem.filter(|stem| starts && !stem.is_empty()) {
            forms.push((format!("{stem}{}", text(next)), None, vec![*item, next]));
            forms.push((format!("{stem}-{}", text(next)), None, vec![*item, next]));
        }
    }
    forms
}

/// Each part gets the shift of its own letters.
fn join_parts(links: &mut Links<'_, '_>, old: &[usize], new: &[usize]) {
    let (before, after) = (links.sides.before, links.sides.after);
    let letters = |side: &Side<'_>, items: &[usize]| -> Vec<(usize, Point)> {
        let of = |item: &usize| {
            let elements = side.elements(*item).into_iter();
            let origins = elements.filter_map(|element| match &element.content {
                Content::Glyph(glyph) => Some(glyph.origin),
                _ => None,
            });
            origins.map(|origin| (*item, origin)).collect::<Vec<_>>()
        };
        items.iter().flat_map(of).collect()
    };
    let (a, b) = (letters(before, old), letters(after, new));
    // The hyphen of a divided word has no counterpart, so the letters behind it are one further on.
    let behind = |parts: &[usize], letters: &[(usize, Point)], n: usize| match parts {
        [first, _] => {
            let hyphen = letters.iter().filter(|(item, _)| item == first).count().saturating_sub(1);
            if n >= hyphen { n + 1 } else { n }
        }
        _ => n,
    };
    for n in 0..a.len().max(b.len()) {
        let pair = (a.get(behind(old, &a, n)), b.get(behind(new, &b, n)));
        let (Some((i, from)), Some((j, to))) = pair else { continue };
        links.join_if_free(*i, *j, apart(*from, *to));
    }
}
