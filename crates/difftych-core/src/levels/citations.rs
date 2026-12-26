//! The rule for citations: numbers in square brackets, in the text and in the list of references.
//!
//! A citation that names another work looks just like one whose work got another number, and a number
//! in brackets may be no citation at all. So the new number must be that which the work has in the list
//! or behind the link.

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
    /// Those that stand alone at the start of a line, as an entry of the list of references does.
    starts: BTreeSet<usize>,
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
    let numbering = Numbering::new(&sides, &pairs, links, facts);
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

/// Which new number each old one got in the list of references, or by the links to it.
struct Numbering {
    listed: BTreeMap<u32, u32>,
    /// The old and the new numbers that have an entry in a list that was read.
    entries: Sides<BTreeSet<u32>>,
}

impl Numbering {
    fn new(found: &Sides<Found>, pairs: &[(usize, usize)], links: &Links<'_, '_>, facts: &Facts<'_>) -> Self {
        let numbers = |found: &Found| found.entries.iter().map(|one| found.all[*one].numbers[0]).collect();
        let (before, after) = (&found.before, &found.after);
        let mut listed = BTreeMap::new();
        // A link to the work also tells the number of an entry that stands alone on its page.
        for (old, new) in pairs {
            let (old, new) = (&before.all[*old], &after.all[*new]);
            let name = work(facts.documents.before, links.sides.before, old);
            let is_sure = name.is_some() && name == work(facts.documents.after, links.sides.after, new);
            if is_sure && old.words.len() == old.numbers.len() {
                listed.extend(old.numbers.iter().copied().zip(new.numbers.iter().copied()));
            }
        }
        // A list of one entry only shows as a list on the side where it has more.
        let is_entry = |(old, new): &&(usize, usize)| {
            (before.entries.contains(old) || after.entries.contains(new))
                && before.starts.contains(old)
                && after.starts.contains(new)
        };
        let number = |(old, new): &(usize, usize)| (before.all[*old].numbers[0], after.all[*new].numbers[0]);
        // The words behind the number say which work it is. They matter where an entry was taken out,
        // since the next one then stands in its place.
        let has_its_words = |(old, new): &&(usize, usize)| {
            let next = links.sides.before.items[before.all[*old].words[0]].place.next;
            let partner = next.and_then(|word| links.before[word]).map(|link| link.item);
            partner.is_some_and(|word| {
                links.sides.after.items[word].place.previous == Some(after.all[*new].words[0])
            })
        };
        let (sure, others): (Vec<_>, Vec<_>) = pairs.iter().filter(is_entry).partition(has_its_words);
        listed.extend(sure.into_iter().map(number));
        for (from, to) in others.into_iter().map(number) {
            if !listed.values().any(|one| *one == to) {
                listed.entry(from).or_insert(to);
            }
        }
        Self { listed, entries: Sides { before: numbers(before), after: numbers(after) } }
    }

    fn allows(&self, sides: Sides<&Side<'_>>, facts: &Facts<'_>, (old, new): (&Citation, &Citation)) -> bool {
        let names =
            (work(facts.documents.before, sides.before, old), work(facts.documents.after, sides.after, new));
        if let (Some(from), Some(to)) = names {
            return from == to;
        }
        old.numbers.iter().zip(&new.numbers).all(|(from, to)| match self.listed.get(from) {
            Some(listed) => listed == to,
            // The entry may stand on a page that looks the same and was not read.
            None => from == to && !self.entries.before.contains(from) && !self.entries.after.contains(to),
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
        let (starts, entries) = (BTreeSet::new(), BTreeSet::new());
        let mut found = Self { all: Vec::new(), of_word: HashMap::new(), starts, entries };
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
        found.starts = (0..found.all.len()).filter(|index| found.all[*index].starts_entry(side)).collect();
        found.entries = found.entries(side);
        found
    }

    /// Two numbers or more below each other, each the next one. The list may go on in another column or
    /// on the next page.
    fn entries(&self, side: &Side<'_>) -> BTreeSet<usize> {
        let word = |index: usize| &side.items[self.all[index].words[0]];
        let mut starts: Vec<usize> = self.starts.iter().copied().collect();
        starts.sort_by(|a, b| {
            (word(*a).page, *a).cmp(&(word(*b).page, *b)).then(word(*a).at.y.total_cmp(&word(*b).at.y))
        });
        let mut entries = BTreeSet::new();
        for two in starts.windows(2) {
            let (upper, lower) = (word(two[0]), word(two[1]));
            let is_below =
                upper.page == lower.page && (upper.at.x - lower.at.x).abs() < NEAR + upper.area.width();
            let goes_on = entries.contains(&two[0])
                && (upper.page + 1 == lower.page || upper.page == lower.page && lower.at.y < upper.at.y);
            let counts = self.all[two[0]].numbers[0] + 1 == self.all[two[1]].numbers[0];
            if counts && (is_below || goes_on) {
                entries.extend(two);
            }
        }
        entries
    }
}

impl Citation {
    fn starts_entry(&self, side: &Side<'_>) -> bool {
        let is_bare = self.words.len() == 1 && self.around == "[]" && self.numbers.len() == 1;
        is_bare && side.items[self.words[0]].place.starts_line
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
