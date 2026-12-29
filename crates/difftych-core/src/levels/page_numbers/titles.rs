//! Whether the title of an entry stands on the page that its number names.

use std::collections::{BTreeSet, HashMap};

use difftych_model::Word;

use super::super::items::Side;
use super::super::noise::{parts, text};
use super::super::rows::{Place, order};
use super::Names;
use crate::pages::Running;

/// The titles that may stand on the pages of one document.
pub struct Titles<'t, 'a> {
    side: &'t Side<'a>,
    names: &'t Names,
    /// The pages with each printed number.
    printed: HashMap<u64, Vec<usize>>,
    /// The words of the pages that were asked for.
    read: HashMap<usize, Vec<(String, Place)>>,
}

impl<'t, 'a> Titles<'t, 'a> {
    pub fn new(side: &'t Side<'a>, names: &'t Names, running: &Running) -> Self {
        let mut printed: HashMap<u64, Vec<usize>> = HashMap::new();
        for (number, page) in side.read {
            for one in running.numbers(page).into_iter().filter(|one| one.counts) {
                // "3/12" is page 3.
                printed.entry(one.values[0]).or_default().push(*number);
            }
        }
        Self { side, names, printed, read: HashMap::new() }
    }

    /// The pages with this number, as their name or printed on them, on which the title fills a line or
    /// some. The page of the list itself says nothing.
    pub fn pages(&mut self, title: &[usize], number: usize) -> Vec<usize> {
        let title: Vec<String> = title.iter().map(|word| letters(text(self.side, *word))).collect();
        let title = title[title.iter().take_while(|word| !has_letters(word)).count()..].concat();
        if title.is_empty() {
            return Vec::new();
        }
        let name = parts(text(self.side, number)).1;
        let named = self.names.pages.get(name).into_iter().flatten();
        let printed = name.parse().ok().and_then(|value: u64| self.printed.get(&value));
        let mut pages: BTreeSet<usize> = named.chain(printed.into_iter().flatten()).copied().collect();
        pages.remove(&self.side.items[number].page);
        pages.into_iter().filter(|page| self.stands_on(&title, *page)).collect()
    }

    fn stands_on(&mut self, title: &str, page: usize) -> bool {
        let words = self.read.entry(page).or_insert_with(|| words(self.side, page));
        (0..words.len()).any(|word| words[word].1.starts_line && fills_lines(words, word, title))
    }
}

/// Whether a title, behind its own number, starts with the line of a word and ends with it or a later one.
fn fills_lines(words: &[(String, Place)], first: usize, title: &str) -> bool {
    let mut left = title;
    let mut next = Some(first);
    while let Some(word) = next {
        let (said, place) = &words[word];
        let is_before = left.len() == title.len() && !has_letters(said);
        if left.is_empty() {
            return place.starts_line;
        }
        if !is_before {
            let Some(rest) = left.strip_prefix(said.as_str()) else { return false };
            left = rest;
        }
        next = place.next;
    }
    left.is_empty()
}

/// The words of a page that can be seen, by their letters and digits.
fn words(side: &Side<'_>, page: usize) -> Vec<(String, Place)> {
    let Some(page) = side.read.get(&page) else { return Vec::new() };
    let seen = page.words.iter().filter(|word| !word.hidden && !word.elements.is_empty());
    let seen: Vec<&Word> = seen.collect();
    let places = order(&seen).places;
    seen.iter().map(|word| letters(&word.text)).zip(places).collect()
}

/// Without signs and capitals, so that a hyphen at the end of a line or another kind of quote does not matter.
fn letters(text: &str) -> String {
    text.chars().filter(|sign| sign.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn has_letters(text: &str) -> bool {
    text.contains(char::is_alphabetic)
}

#[cfg(test)]
mod tests {
    use super::{Place, fills_lines, letters};

    /// Whether a title starts with the first of some lines that follow each other.
    fn is_title(title: &str, lines: &[&str]) -> bool {
        let words = lines.iter().flat_map(|line| line.split(' ').enumerate());
        let mut words: Vec<(String, Place)> = words
            .enumerate()
            .map(|(n, (at, word))| {
                let place = Place { previous: n.checked_sub(1), next: Some(n + 1), starts_line: at == 0 };
                (letters(word), place)
            })
            .collect();
        words.last_mut().unwrap().1.next = None;
        fills_lines(&words, 0, &letters(title))
    }

    #[test]
    fn a_title_fills_its_lines() {
        assert!(is_title("Rain and wind", &["Rain and wind"]));
        assert!(is_title("Rain and wind", &["2.3 RAIN and", "wind", "It is wet."]));
        assert!(is_title("Rainfall in 2024", &["Rain-", "fall in 2024", "It is wet."]));
        assert!(is_title("“Rain”", &["§ 4 »Rain«"]));
    }

    #[test]
    fn words_in_a_text_are_no_title() {
        assert!(!is_title("Rain", &["Rain is wet."]));
        assert!(!is_title("Rain", &["Rain ..... 3"]));
        assert!(!is_title("Rain", &["The Rain"]));
        assert!(!is_title("Rain and wind", &["Rain and"]));
        assert!(!is_title("Rain", &["Rainfall"]));
        assert!(!is_title("Rain", &["4", ""]));
    }
}
