//! The rule for page numbers. A number is one if it is the name the PDF gives its page and stands where
//! page numbers do, if it is the name of a page and leads there, or if it stands in the header or footer
//! and counts with the pages. "Task 3", "3 apples" and "(3)" behind a formula are none, even on page 3.

use std::collections::{BTreeSet, HashMap, HashSet};

use difftych_model::{Document, Page, Target};

use super::items::{Kind, Side};
use super::links::{Link, Links, far};
use super::noise::{Facts, Ruled, join_copy, parts, target, text};
use super::own_numbers::printing;
use super::slots::Slots;
use super::totals::{Counted, is_linked, only_counts};
use crate::compare::Rule;
use crate::pages::{Number, Running, is_outermost, numbers_in};
use crate::result::Sides;

/// What may stand beside a mere number that is a page number, in the languages of most decks.
pub const BESIDE: [&str; 29] = [
    "page",
    "pages",
    "p",
    "pp",
    "slide",
    "slides",
    "frame",
    "sheet",
    "of",
    "out",
    "seite",
    "seiten",
    "s",
    "folie",
    "folien",
    "blatt",
    "von",
    "aus",
    "diapositive",
    "diapo",
    "sur",
    "de",
    "página",
    "pagina",
    "diapositiva",
    "di",
    "strona",
    "z",
    "sida",
];

/// A number that got wider may have moved by so much and still stand at its place, in pt.
const STAYS: f32 = 5.0;

/// On so many pages the name of the page must stand at one place outside of header and footer, and on
/// half of all, to be a page number there. Fewer may be the numbers of tasks.
const FEWEST: usize = 3;

/// The pages with each name.
struct Names {
    pages: HashMap<String, Vec<usize>>,
    /// Whether the PDF names its pages. Else they count from 1, as every viewer shows them.
    given: bool,
    /// Where the names are printed on many pages, wherever that is.
    spots: HashSet<Spot>,
    /// The pages that have their own name where page numbers stand.
    printing: BTreeSet<usize>,
    /// What they have in common.
    counted: Counted,
}

/// The baseline of a word and its left or right end, in whole pt. A number that gets wider keeps one.
type Spot = (i32, i32, bool);

pub fn ignore(
    links: &mut Links<'_, '_>,
    facts: &Facts<'_>,
    slots: &Slots,
    pairs: &[(usize, usize)],
    found: &mut Vec<Ruled>,
) {
    let names = Sides {
        before: names(facts.documents.before, links.sides.before, facts.running),
        after: names(facts.documents.after, links.sides.after, facts.running),
    };
    let has_digit =
        |item: &usize| text(links.sides.before, *item).contains(|sign: char| sign.is_ascii_digit());
    let numbers: Vec<usize> = (0..links.before.len()).filter(has_digit).collect();
    for item in numbers {
        let ends = slots.of(links, (item, item)).into_iter().flat_map(|slot| slot.ends());
        let partner = ends.into_iter().find(|other| is_named(links, facts, (&names, slots), (item, *other)));
        if let Some(other) = partner {
            join_kept(links, pairs, (item, other), found);
        }
    }
    by_place(links, facts, pairs, found);
}

/// Joins two numbers. A page that was split has a number on both parts, so one that stayed at its place
/// on another partner page keeps that partner.
fn join_kept(
    links: &mut Links<'_, '_>,
    pairs: &[(usize, usize)],
    (before, after): (usize, usize),
    found: &mut Vec<Ruled>,
) {
    let (old, new) = (links.sides.before, links.sides.after);
    let (i, j) = (old.items[before].page, new.items[after].page);
    let stays = |link: Link| link.same && far(link.by) <= STAYS;
    let keeps = Sides {
        before: links.before[before].is_some_and(|link| {
            let there = new.items[link.item].page;
            stays(link) && there != j && pairs.contains(&(i, there))
        }),
        after: links.after[after].is_some_and(|link| {
            let there = old.items[link.item].page;
            stays(link) && there != i && pairs.contains(&(there, j))
        }),
    };
    if !(keeps.before && keeps.after) {
        join_copy(links, Rule::PageNumbers, (&[before], &[after]), keeps, found);
    }
}

fn names(document: &Document, side: &Side<'_>, running: &Running) -> Names {
    let given = document.pages.iter().any(|page| page.label.is_some());
    let mut pages: HashMap<String, Vec<usize>> = HashMap::new();
    for (number, page) in document.pages.iter().enumerate() {
        let name = if given { page.label.clone().unwrap_or_default() } else { (number + 1).to_string() };
        if !name.is_empty() {
            pages.entry(name).or_default().push(number);
        }
    }
    let spots = if given { printed(document, side) } else { HashSet::new() };
    let labels = document.pages.iter().filter_map(|page| page.label.as_deref()).map(numbers_in);
    let counted = Counted::new(&labels.collect::<Vec<_>>(), document.pages.len());
    Names { pages, given, spots, printing: printing(document, side.pages, running), counted }
}

/// Where many pages have their name.
fn printed(document: &Document, side: &Side<'_>) -> HashSet<Spot> {
    let mut seen: HashMap<Spot, HashSet<usize>> = HashMap::new();
    for page in side.pages() {
        let Some(name) = document.pages.get(page).and_then(|page| page.label.as_deref()) else { continue };
        let is_name = |item: &usize| parts(text(side, *item)).1 == name && stands_free(side, *item);
        for spot in side.on(page).filter(is_name).flat_map(|item| spots(side, item)) {
            seen.entry(spot).or_default().insert(page);
        }
    }
    let all = side.pages().count();
    let often = |pages: &HashSet<usize>| pages.len() >= FEWEST && 2 * pages.len() >= all;
    seen.into_iter().filter(|(_, pages)| often(pages)).map(|(spot, _)| spot).collect()
}

fn spots(side: &Side<'_>, item: usize) -> [Spot; 2] {
    let item = &side.items[item];
    let whole = |length: f32| length.round() as i32;
    let line = whole(item.at.y);
    [(line, whole(item.area.left), false), (line, whole(item.area.right), true)]
}

/// Whether a word stands where its page has its number. If one counts with the pages in the header or
/// footer, it is that one. Else it may stand at a place that has the names of many pages, or at the very
/// edge, as on the first page of a chapter. In a document that prints no page numbers a number at the edge
/// is mere text, so another page must have its own.
fn is_in_place(side: &Side<'_>, running: &Running, names: &Names, item: usize) -> bool {
    let (own, page) = (side.items[item].page, side.page(item));
    let Kind::Word(word) = side.items[item].kind else { return false };
    let mut counting = running.numbers(page).into_iter().filter(|number| number.counts).peekable();
    if counting.peek().is_some() {
        return counting.any(|number| number.word == word);
    }
    spots(side, item).iter().any(|spot| names.spots.contains(spot))
        || names.printing.iter().any(|other| *other != own) && is_outermost(page, word)
}

/// Whether two words are the names of two versions of one page.
fn is_named(
    links: &Links<'_, '_>,
    facts: &Facts<'_>,
    (names, slots): (&Sides<Names>, &Slots),
    (before, after): (usize, usize),
) -> bool {
    let (old, new) = (links.sides.before, links.sides.after);
    let (a, b) = (parts(text(old, before)), parts(text(new, after)));
    if (a.0, a.2) != (b.0, b.2) || a.1 == b.1 || !links.same_writing(before, after, false) {
        return false;
    }
    let (Some(from), Some(to)) = (names.before.pages.get(a.1), names.after.pages.get(b.1)) else {
        return false;
    };
    let own = (old.items[before].page, new.items[after].page);
    let is_own = from.contains(&own.0) && to.contains(&own.1) && facts.partners.contains(&own);
    // "3:07" can hardly be anything else.
    let is_plain = |name: &str| name.chars().all(char::is_alphanumeric);
    if !is_plain(a.1) || !is_plain(b.1) {
        let ((pattern, from_values), (other, to_values)) = (numbers_in(a.1), numbers_in(b.1));
        let counted = (&names.before.counted, &names.after.counted);
        if pattern == other && !only_counts(counted, &pattern, (&from_values, &to_values)) {
            return false;
        }
        return is_own || from.iter().any(|i| to.iter().any(|j| facts.partners.contains(&(*i, *j))));
    }
    if is_own && names.before.given && names.after.given {
        if !stands_free(old, before) || !stands_free(new, after) {
            return false;
        }
        if is_in_place(old, facts.running, &names.before, before)
            && is_in_place(new, facts.running, &names.after, after)
        {
            return true;
        }
    }
    // In a table of contents the link may be on the title alone.
    let leads = |document: &Document, side: &Side<'_>, item: usize, pages: &[usize]| {
        let is_after = std::ptr::eq(side, new);
        let left = || slots.left(side, is_after, item).and_then(|left| target(document, side, left));
        match target(document, side, item).or_else(left) {
            Some(Target::Page { page, .. }) => Some(*page).filter(|page| pages.contains(page)),
            _ => None,
        }
    };
    let from = leads(facts.documents.before, old, before, from);
    let to = leads(facts.documents.after, new, after, to);
    from.zip(to).is_some_and(|pages| facts.partners.contains(&pages))
}

/// Whether no word beside a number says that it counts something else.
fn stands_free(side: &Side<'_>, item: usize) -> bool {
    let place = side.items[item].place;
    let next = place.next.filter(|next| !side.items[*next].place.starts_line);
    let previous = place.previous.filter(|_| !place.starts_line);
    previous.into_iter().chain(next).all(|beside| {
        let word = parts(text(side, beside)).1.to_lowercase();
        !word.contains(char::is_alphabetic) || BESIDE.contains(&word.as_str())
    })
}

/// Numbers in headers and footers.
fn by_place(links: &mut Links<'_, '_>, facts: &Facts<'_>, pairs: &[(usize, usize)], found: &mut Vec<Ruled>) {
    let (old, new) = (links.sides.before, links.sides.after);
    let counted = Sides {
        before: counted(facts, facts.documents.before, old),
        after: counted(facts, facts.documents.after, new),
    };
    // The whole word, since the day of a date may be the number of pages too.
    let is_total =
        |number: &Number, counted: &Counted| matches!(number.values[..], [value] if counted.is_total(value));
    for (i, j) in pairs {
        let (Some(before), Some(after)) = (old.pages.get(i), new.pages.get(j)) else { continue };
        let (olds, numbers) = (facts.running.numbers(before), facts.running.numbers(after));
        let counts_at = |side: &Side<'_>, numbers: &[Number], at: usize| {
            let Kind::Word(word) = side.items[at].kind else { return false };
            numbers.iter().any(|number| number.counts && number.word == word)
        };
        for number in &olds {
            let same = |other: &&Number| other.place == number.place && other.counts == number.counts;
            let Some(other) = numbers.iter().find(same) else { continue };
            let (Some(a), Some(b)) = (item(old, *i, number.word), item(new, *j, other.word)) else {
                continue;
            };
            let counts = if number.counts {
                let values = (&number.values[..], &other.values[..]);
                only_counts((&counted.before, &counted.after), &number.place.0, values)
            } else {
                is_total(number, &counted.before)
                    && is_total(other, &counted.after)
                    && is_linked(old, a, |at| counts_at(old, &olds, at))
                    && is_linked(new, b, |at| counts_at(new, &numbers, at))
            };
            let is_new = said(before, number) != said(after, other)
                && links.before[a].is_none_or(|link| link.item != b)
                && links.after[b].is_none_or(|link| link.item != a);
            if counts
                && is_new
                && stands_free(old, a)
                && stands_free(new, b)
                && links.same_writing(a, b, false)
            {
                join_kept(links, pairs, (a, b), found);
            }
        }
    }
}

fn said<'a>(page: &'a Page, number: &Number) -> &'a str {
    &page.words[number.word].text
}

/// The printed page numbers.
fn counted(facts: &Facts<'_>, document: &Document, side: &Side<'_>) -> Counted {
    let numbers = side.pages.values().flat_map(|page| facts.running.numbers(page));
    let words: Vec<_> =
        numbers.filter(|number| number.counts).map(|number| (number.place.0, number.values)).collect();
    Counted::new(&words, document.pages.len())
}

/// The item of a word, given as its place in the list of the page.
fn item(side: &Side<'_>, page: usize, word: usize) -> Option<usize> {
    side.on(page).find(|item| matches!(side.items[*item].kind, Kind::Word(index) if index == word))
}

#[cfg(test)]
mod tests {
    use super::super::noise::parts;

    #[test]
    fn signs_around_a_number_do_not_belong_to_it() {
        assert_eq!(parts("(3:07),"), ("(", "3:07", "),"));
        assert_eq!(parts("–"), ("–", "", ""));
    }
}
