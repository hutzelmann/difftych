//! The rule for citations: numbers in square brackets, in the text and in the list of references.
//!
//! A citation that names another work looks just like one whose work got another number. So each old
//! number must have one new number throughout, that which its work has in the list or behind the link.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use difftych_model::{Document, Target};

use super::items::Side;
use super::links::Links;
use super::noise::{Facts, Ruled, join, target, text};
use super::slots::Slots;
use crate::compare::{Pages, Rule};
use crate::result::Sides;

/// A citation has no more words than this.
const MOST: usize = 24;
/// Entries of a list start at one place, in pt.
const NEAR: f32 = 1.0;

/// One or more numbers in brackets, such as "[7–9]," or "[3][4]".
#[derive(Debug, Clone, PartialEq, Eq)]
struct Citation {
    words: Vec<usize>,
    /// The text without the numbers.
    around: String,
    numbers: Vec<u32>,
}

/// The citations of one document.
struct Found {
    all: Vec<Citation>,
    /// For each word the citation it belongs to.
    of_word: HashMap<usize, usize>,
    /// Those that start an entry of the list of references.
    entries: BTreeSet<usize>,
}

pub fn ignore(links: &mut Links<'_, '_>, facts: &Facts<'_>, slots: &Slots, found: &mut Vec<Ruled>) {
    let sides = Sides { before: Found::new(links.sides.before), after: Found::new(links.sides.after) };
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (index, citation) in sides.before.all.iter().enumerate() {
        let ends = (citation.words[0], citation.words[citation.words.len() - 1]);
        let near = slots.of(links, ends).into_iter().flat_map(|slot| slot.ends());
        let partner = |word: usize| links.before[word].map(|link| link.item);
        let other = near
            .chain(partner(ends.0))
            .filter_map(|word| sides.after.of_word.get(&word).copied())
            .find(|other| fits(citation, &sides.after.all[*other]));
        pairs.extend(other.map(|other| (index, other)));
    }
    if pairs.iter().all(|(old, new)| sides.before.all[*old].numbers == sides.after.all[*new].numbers) {
        return;
    }
    let numbering = Numbering::new(&sides, &pairs, links.sides, facts);
    for (old, new) in &pairs {
        let (before, after) = (&sides.before.all[*old], &sides.after.all[*new]);
        let same_writing = || links.same_writing(before.words[0], after.words[0], false);
        let is_same = before.numbers == after.numbers;
        if !is_same && same_writing() && numbering.allows(links.sides, facts, (before, after)) {
            join(links, Rule::Citations, (&before.words, &after.words), found);
        }
    }
}

fn fits(old: &Citation, new: &Citation) -> bool {
    old.around == new.around && old.numbers.len() == new.numbers.len()
}

/// Which new number each old one got.
struct Numbering {
    /// By the list of references.
    listed: BTreeMap<u32, u32>,
    /// The old and the new numbers that have an entry in a list that was read.
    entries: Sides<BTreeSet<u32>>,
    /// By the text.
    used: BTreeMap<u32, BTreeSet<u32>>,
}

impl Numbering {
    fn new(
        found: &Sides<Found>,
        pairs: &[(usize, usize)],
        sides: Sides<&Side<'_>>,
        facts: &Facts<'_>,
    ) -> Self {
        let numbers = |found: &Found| found.entries.iter().map(|one| found.all[*one].numbers[0]).collect();
        let mut numbering = Self {
            listed: BTreeMap::new(),
            entries: Sides { before: numbers(&found.before), after: numbers(&found.after) },
            used: BTreeMap::new(),
        };
        for (old, new) in pairs {
            let is_entry = found.before.entries.contains(old) && found.after.entries.contains(new);
            let (old, new) = (&found.before.all[*old], &found.after.all[*new]);
            for (from, to) in old.numbers.iter().zip(&new.numbers) {
                numbering.used.entry(*from).or_default().insert(*to);
                if is_entry {
                    numbering.listed.insert(*from, *to);
                }
            }
        }
        // Pages that look the same are in no pair here, and their numbers stayed.
        for (_, page) in facts
            .partners
            .iter()
            .filter(|(i, j)| sides.before.on(*i).is_empty() && sides.after.on(*j).is_empty())
        {
            let Some(page) = sides.after.pages.get(page) else { continue };
            for word in page.words.iter().filter(|word| !word.hidden) {
                if let Some((_, numbers)) = read(&word.text) {
                    for one in numbers {
                        numbering.used.entry(one).or_default().insert(one);
                    }
                }
            }
        }
        numbering
    }

    fn allows(&self, sides: Sides<&Side<'_>>, facts: &Facts<'_>, (old, new): (&Citation, &Citation)) -> bool {
        let names =
            (work(facts.documents.before, sides.before, old), work(facts.documents.after, sides.after, new));
        if let (Some(from), Some(to)) = names {
            return from == to;
        }
        // "[1, 25]" and "[1, n]" may be intervals as well, if there is no list.
        let has_list = !self.entries.before.is_empty() && !self.entries.after.is_empty();
        let is_doubtful = old.around.contains(char::is_alphabetic)
            || old.numbers.iter().zip(&new.numbers).any(|(from, to)| from == to);
        if !has_list && is_doubtful {
            return false;
        }
        old.numbers.iter().zip(&new.numbers).all(|(from, to)| match self.listed.get(from) {
            Some(listed) => listed == to,
            None => {
                let is_known =
                    self.entries.before.contains(from) || self.listed.values().any(|one| one == to);
                !is_known && self.used.get(from).is_none_or(|all| all.len() == 1)
            }
        })
    }
}

/// The names of the works a citation leads to, as BibTeX keys in the names of the places.
fn work<'d>(document: &'d Document, side: &Side<'_>, citation: &Citation) -> Option<Vec<&'d str>> {
    let name = |word: &usize| match target(document, side, *word)? {
        // Other names may hold the number itself.
        Target::Page { name: Some(name), .. } if name.starts_with("cite.") => Some(name.as_str()),
        _ => None,
    };
    citation.words.iter().map(name).collect()
}

/// Whether equal pages have to be read as well: citations differ, and the list of references that tells
/// whether they name the same works is on none of the pages that were read.
pub fn need_more(before: &Pages, after: &Pages) -> bool {
    let words = |pages: &'_ Pages| -> Vec<(i32, u32, bool)> {
        let words = pages.values().flat_map(|page| &page.words).filter(|word| !word.hidden);
        let numbers = words.filter_map(|word| {
            let (around, numbers) = read(&word.text)?;
            Some((word.end.x.round() as i32, *numbers.first()?, around == "[]"))
        });
        numbers.collect()
    };
    // The entries of a list end at one place and count up.
    let has_list = |words: &[(i32, u32, bool)]| {
        words.windows(2).any(|two| two[0].2 && two[1].2 && two[0].0 == two[1].0 && two[0].1 + 1 == two[1].1)
    };
    let sorted = |words: &[(i32, u32, bool)]| {
        let mut numbers: Vec<u32> = words.iter().map(|word| word.1).collect();
        numbers.sort_unstable();
        numbers
    };
    let (old, new) = (words(before), words(after));
    sorted(&old) != sorted(&new) && !(has_list(&old) && has_list(&new))
}

impl Found {
    fn new(side: &Side<'_>) -> Self {
        let mut found = Self { all: Vec::new(), of_word: HashMap::new(), entries: BTreeSet::new() };
        for item in (0..side.items.len()).filter(|item| side.items[*item].is_word()) {
            if found.of_word.contains_key(&item) || !text(side, item).contains('[') || is_formula(side, item)
            {
                continue;
            }
            if let Some(citation) = citation(side, item) {
                found.of_word.extend(citation.words.iter().map(|word| (*word, found.all.len())));
                found.all.push(citation);
            }
        }
        found.entries = found.entries(side);
        found
    }

    /// Two numbers or more below each other, each one with text behind it, and the lower ones greater.
    fn entries(&self, side: &Side<'_>) -> BTreeSet<usize> {
        let place = |index: usize| side.items[self.all[index].words[0]].at;
        let starts = |index: &usize| {
            let citation = &self.all[*index];
            let word = &side.items[citation.words[0]];
            let is_bare = citation.words.len() == 1 && citation.around == "[]" && citation.numbers.len() == 1;
            is_bare && word.place.starts_line
        };
        let mut starts: Vec<usize> = (0..self.all.len()).filter(starts).collect();
        let page = |index: usize| side.items[self.all[index].words[0]].page;
        starts.sort_by(|a, b| (page(*a), *a).cmp(&(page(*b), *b)).then(place(*a).y.total_cmp(&place(*b).y)));
        let mut entries = BTreeSet::new();
        for two in starts.windows(2) {
            let is_list = page(two[0]) == page(two[1])
                && (place(two[0]).x - place(two[1]).x).abs()
                    < NEAR + side.items[self.all[two[0]].words[0]].area.width()
                && self.all[two[0]].numbers[0] + 1 == self.all[two[1]].numbers[0];
            if is_list {
                entries.extend(two);
            }
        }
        entries
    }
}

/// Whether a sign stands before a bracket that makes it a part of a formula, as in "k = [1, 25]".
fn is_formula(side: &Side<'_>, item: usize) -> bool {
    let place = side.items[item].place;
    place.previous.filter(|_| !place.starts_line).is_some_and(|previous| {
        let last = text(side, previous).chars().next_back();
        last.is_some_and(|sign| !sign.is_alphanumeric() && !".,;:!?)]”“’»«\"'–—%\u{fffd}".contains(sign))
    })
}

/// The citation that starts with a word.
fn citation(side: &Side<'_>, first: usize) -> Option<Citation> {
    let next = |item: &usize| side.items[*item].place.next;
    let (mut words, mut all) = (Vec::new(), String::new());
    for item in std::iter::successors(Some(first), next).take(MOST) {
        if !words.is_empty() {
            all.push(' ');
        }
        all.push_str(text(side, item));
        words.push(item);
        if all.matches('[').count() == all.matches(']').count() {
            let (around, numbers) = read(&all)?;
            return Some(Citation { words, around, numbers });
        }
    }
    None
}

/// The numbers of a citation and the text without them. None when it is something else, such as
/// "key[0]", "[1 , 25]" or "[a]".
fn read(text: &str) -> Option<(String, Vec<u32>)> {
    let (mut around, mut numbers) = (String::new(), Vec::new());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let before = &rest[..open];
        let close = open + rest[open..].find(']')?;
        let is_fresh = |sign: char| "([“\"‘'„«]–—-,;~".contains(sign);
        if !before.chars().all(is_fresh) {
            return None;
        }
        around.push_str(before);
        around.push('[');
        // Behind the numbers may stand a place in the work: "[12, p. 3]".
        let inside = &rest[open + 1..close];
        let word = inside.find(char::is_alphabetic).and_then(|at| inside[..at].rfind([',', ';']));
        let (listed, place) = inside.split_at(word.unwrap_or(inside.len()));
        let mut number = String::new();
        for sign in listed.chars().chain([']']) {
            if sign.is_ascii_digit() {
                number.push(sign);
                continue;
            }
            if !number.is_empty() {
                numbers.push(number.parse().ok().filter(|one| (1..10_000).contains(one))?);
                number.clear();
            } else if sign != ' ' {
                // A sign behind another one, a space or nothing.
                return None;
            }
            // How a list is written has no say: "[1, 2]" and "[1,2]".
            if !",;–- ]".contains(sign) {
                return None;
            }
            if !" ]".contains(sign) {
                around.push(sign);
            }
        }
        around.push_str(place);
        around.push(']');
        rest = &rest[close + 1..];
    }
    let is_end = !numbers.is_empty() && !rest.contains(char::is_alphanumeric);
    around.push_str(rest);
    is_end.then_some((around, numbers))
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn citations_are_told_from_other_brackets() {
        let numbers = |text: &str| read(text).map(|(_, numbers)| numbers);
        assert_eq!(read("([7–9]),"), Some(("([–]),".into(), vec![7, 9])));
        assert_eq!(read("[3, 4]."), Some(("[,].".into(), vec![3, 4])));
        assert_eq!(numbers("[3][4]"), Some(vec![3, 4]));
        assert_eq!(read("[2, p. 3]"), Some(("[, p. 3]".into(), vec![2])));
        for text in ["key[1]", "[0]", "[1 , 25]", "[a]", "[]", "[1]st", "[1.5]", "[12", "=[1]", "[20261]"] {
            assert_eq!(numbers(text), None, "{text}");
        }
    }
}
