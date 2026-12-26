//! The rule for references. LaTeX prints "??" for one that it does not know yet, and "[?]" for a
//! citation. The next build fills in the number, and with it maybe a word such as "Section" and the
//! number of the page.

use super::items::Side;
use super::links::{Link, Links};
use super::noise::{Facts, Ruled, join, parts, text};
use super::slots::{Slot, Slots};
use crate::compare::Rule;
use crate::result::Sides;

/// So many words may come in place of one "??".
const MOST: usize = 3;
/// Numbers are shorter than this, in letters.
const LONGEST: usize = 12;

pub fn ignore(links: &mut Links<'_, '_>, facts: &Facts<'_>, slots: &Slots, found: &mut Vec<Ruled>) {
    let sides: Sides<&Side<'_>> = links.sides;
    let is_open = |side: &Side<'_>, item: usize| side.items[item].is_word() && text(side, item).contains('?');
    for item in 0..links.before().len() {
        let is_done = |link: Link| sides.before.items[item].key != sides.after.items[link.item].key;
        if links.before()[item].is_some_and(is_done) {
            continue;
        }
        for slot in slots.of(links, (item, item)) {
            let ends: Vec<usize> = slot.ends().collect();
            if !is_open(sides.before, item) && !ends.iter().any(|end| is_open(sides.after, *end)) {
                continue;
            }
            let Some((old, new)) = filled(links, item, slot.first, &ends) else { continue };
            // The sign for an open reference is bold, so the letters may differ.
            if links.same_writing(old[old.len() - 1], new[new.len() - 1], true) {
                join(links, Rule::References, (&old, &new), found);
                break;
            }
        }
    }
    // Other words change with a reference only where one was filled in.
    if found.iter().any(|one| one.rule == Rule::References) {
        page_names(links, facts, slots, found);
    }
}

/// The words on both sides, one of them a "??" and the others what it stands for.
fn filled(
    links: &Links<'_, '_>,
    item: usize,
    first: Option<usize>,
    ends: &[usize],
) -> Option<(Vec<usize>, Vec<usize>)> {
    let (before, after) = (links.sides.before, links.sides.after);
    if let Some(first) = first {
        let named = named(after, first, text(before, item), |new| {
            links.after()[new].is_none_or(|link| link.item == item)
        });
        if let Some(new) = named {
            return Some((vec![item], new));
        }
        let named = named_before(links, item, first);
        if let Some(old) = named {
            return Some((old, vec![first]));
        }
    }
    let fits = |end: &&usize| {
        let (old, new) = (text(before, item), text(after, **end));
        resolves(old, new) || resolves(new, old)
    };
    ends.iter().find(fits).map(|end| (vec![item], vec![*end]))
}

fn named_before(links: &Links<'_, '_>, item: usize, open: usize) -> Option<Vec<usize>> {
    let (before, after) = (links.sides.before, links.sides.after);
    named(before, item, text(after, open), |old| links.before()[old].is_none_or(|link| link.item == open))
}

/// Some words from `first` on, such as "Section 2.4", if they say what a "??" stands for.
fn named(side: &Side<'_>, first: usize, open: &str, is_free: impl Fn(usize) -> bool) -> Option<Vec<usize>> {
    let next = |item: &usize| side.items[*item].place.next;
    let mut words = Vec::new();
    for item in std::iter::successors(Some(first), next).take(MOST) {
        words.push(item);
        if resolves(open, text(side, item)) {
            return (words.len() > 1).then_some(words);
        }
        if !is_free(item) || !text(side, item).chars().all(char::is_alphabetic) {
            return None;
        }
    }
    None
}

/// The later words from the first one of a slot to its last one, if they are few.
fn between(side: &Side<'_>, slot: Slot) -> Option<Vec<usize>> {
    let (first, last) = (slot.first?, slot.last?);
    let mut words: Vec<usize> =
        std::iter::successors(Some(first), |item| side.items[*item].place.next).take(MOST).collect();
    let end = words.iter().position(|item| *item == last)?;
    words.truncate(end + 1);
    Some(words)
}

/// Whether a text is another one with a number in place of its "??" or "[?]".
fn resolves(open: &str, filled: &str) -> bool {
    let (sign, from) = match (open.find("??"), open.find("[?]")) {
        (Some(at), _) => ("??", at),
        (None, Some(at)) => ("?", at + 1),
        _ => return false,
    };
    let number =
        filled.strip_prefix(&open[..from]).and_then(|rest| rest.strip_suffix(&open[from + sign.len()..]));
    number.is_some_and(|number| {
        number.contains(|sign: char| sign.is_ascii_digit())
            && number.chars().count() <= LONGEST
            && number.chars().all(|sign| sign.is_alphanumeric() || ".:-–".contains(sign))
    })
}

/// Joins words around which the name of a page came or went: "chapter 2:" and "chapter 2 3:07:".
fn page_names(links: &mut Links<'_, '_>, facts: &Facts<'_>, slots: &Slots, found: &mut Vec<Ruled>) {
    let documents = &facts.documents;
    let is_name = |document: &difftych_model::Document, word: &str| {
        let name = parts(word).1;
        // A mere number may count anything.
        !name.chars().all(char::is_alphanumeric)
            && document.pages.iter().any(|page| page.label.as_deref() == Some(name))
    };
    // What a text says without the names of pages, and whether it has any.
    let without = |side: &Side<'_>, document: &difftych_model::Document, words: &[usize]| {
        let mut names = false;
        let mut left = String::new();
        for word in words.iter().map(|item| text(side, *item)) {
            let is_name = is_name(document, word);
            names |= is_name;
            left.push_str(&if is_name { word.replacen(parts(word).1, "", 1) } else { word.to_owned() });
        }
        (left, names)
    };
    let sides: Sides<&Side<'_>> = links.sides;
    for item in 0..links.before().len() {
        let next = |item: &usize| sides.before.items[*item].place.next;
        let run: Vec<usize> = std::iter::successors(Some(item), next).take(MOST).collect();
        let found_for = |old: &[usize]| {
            let before = without(sides.before, documents.before, old);
            slots.of(links, (old[0], old[old.len() - 1])).into_iter().find_map(|slot| {
                let new = between(sides.after, slot)?;
                let after = without(sides.after, documents.after, &new);
                let is_theirs =
                    |item: &usize| links.before()[*item].is_none_or(|link| new.contains(&link.item));
                let is_ours = |item: &usize| links.after()[*item].is_none_or(|link| old.contains(&link.item));
                let fits = before.1 != after.1 && before.0 == after.0;
                (fits && old.iter().all(is_theirs) && new.iter().all(is_ours)).then_some(new)
            })
        };
        let runs = (1..=run.len()).map(|length| &run[..length]);
        let words = runs.into_iter().find_map(|old| found_for(old).map(|new| (old, new)));
        if let Some((old, new)) = words {
            join(links, Rule::References, (old, &new), found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::resolves;

    #[test]
    fn only_a_number_fills_a_reference() {
        assert!(resolves("??", "2.4") && resolves("(??),", "(3:07),") && resolves("[?]", "[12]"));
        assert!(!resolves("??", "really") && !resolves("(??)", "2.4") && !resolves("What?", "2"));
        assert!(!resolves("2.3", "2.4"));
    }
}
