//! The rules for noise. Each finds words that say something else and mean the same, and makes them
//! partners. Whatever else differs on the page keeps its mark.

use std::collections::{BTreeMap, BTreeSet};

use difftych_model::{Document, Target};

use super::belong::Belong;
use super::items::Side;
use super::leaders::Entries;
use super::links::Links;
use super::slots::Slots;
use super::{citations, list_numbers, page_numbers, references};
use crate::compare::{Rule, Settings};
use crate::pages::Running;
use crate::result::{Note, Sides, Value};

/// So many numbers are named to people; programs get all.
const NAMED: usize = 5;

/// So many times all rules run at most. Of numbers in a row such as "1:9, 1:10, 1:11" each needs the one before.
const ROUNDS: usize = 12;

/// What a number was and what it is now.
type Number = (String, String);

/// Some words of one place that mean the same as before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruled {
    pub rule: Rule,
    /// The first word on both sides.
    pub items: (usize, usize),
    /// Pages from 0.
    pub pages: (usize, usize),
    pub before: String,
    pub after: String,
}

/// What the rules look at.
pub struct Facts<'f> {
    pub documents: Sides<&'f Document>,
    pub belong: &'f Belong<'f>,
    pub running: &'f Running,
    /// The lines of tables of contents and the like.
    pub entries: &'f Entries,
}

/// Runs all rules that are on.
pub fn ignore(
    links: &mut Links<'_, '_>,
    facts: &Facts<'_>,
    pairs: &[(usize, usize)],
    settings: &Settings,
) -> Vec<Ruled> {
    let slots = Slots::new(&links.sides, pairs);
    let is_on = |rule| !settings.without.contains(&rule);
    let citations = is_on(Rule::Citations).then(|| citations::Known::new(links.sides));
    let page_numbers = is_on(Rule::PageNumbers).then(|| page_numbers::Known::new(links.sides, facts));
    let mut found = Vec::new();
    // A number may stand beside another one, so what the first round joins helps the second one.
    for round in 0..ROUNDS {
        if is_on(Rule::References) {
            references::ignore(links, facts, &slots, &mut found);
        }
        if let Some(known) = &citations {
            known.ignore(links, facts, &slots, &mut found);
        }
        if let Some(known) = &page_numbers {
            known.ignore(links, (facts, &slots), pairs, &mut found);
        }
        if !take_signs(links, &found) && round > 0 {
            break;
        }
    }
    if is_on(Rule::ListNumbers) {
        list_numbers::ignore(links, facts, &mut found);
    }
    found
}

/// Lets a sign that stands alone behind a number go with it, as the comma behind a number in a box. When 1:9 and
/// 1:10 become 1:10 and 1:11, it went with the 1:10 that was there before. Tells whether one did.
fn take_signs(links: &mut Links<'_, '_>, found: &[Ruled]) -> bool {
    let (old, new) = (links.sides.before, links.sides.after);
    let behind = |side: &Side<'_>, item: usize| {
        side.items[item].place.next.filter(|next| !side.items[*next].place.starts_line)
    };
    let mut has_moved = false;
    for (before, after) in found.iter().map(|one| one.items) {
        if links.before()[before].is_none_or(|link| link.item != after) {
            continue;
        }
        let Some((sign, other)) = behind(old, before).zip(behind(new, after)) else { continue };
        let is_sign = parts(text(old, sign)).1.is_empty() && old.items[sign].key == new.items[other].key;
        if is_sign && links.before()[sign].is_none_or(|link| link.item != other) {
            links.part_before(sign);
            links.part_after(other);
            links.join(sign, other);
            has_moved = true;
        }
    }
    has_moved
}

/// Takes the numbers of a list that counted on as moved, also where they stand still: a change elsewhere pushed
/// them on. So a number that only looks like one of the list never goes dark.
pub fn push_counted(links: &Links<'_, '_>, found: &[Ruled], placed: &mut Sides<Vec<bool>>) {
    for (before, after) in found.iter().filter(|one| one.rule == Rule::ListNumbers).map(|one| one.items) {
        if links.before()[before].is_some_and(|link| link.item == after) {
            (placed.before[before], placed.after[after]) = (true, true);
        }
    }
}

/// Joins some words and keeps what they say.
pub fn join(links: &mut Links<'_, '_>, rule: Rule, words: (&[usize], &[usize]), found: &mut Vec<Ruled>) {
    join_copy(links, rule, words, Sides::default(), found);
}

/// The same for words of which one side may keep the partners it has on another page.
pub fn join_copy(
    links: &mut Links<'_, '_>,
    rule: Rule,
    (before, after): (&[usize], &[usize]),
    keeps: Sides<bool>,
    found: &mut Vec<Ruled>,
) {
    let (old, new) = (links.sides.before, links.sides.after);
    let (Some(first), Some(other)) = (before.first(), after.first()) else { return };
    let said = trimmed(said(rule, old, before), said(rule, new, after));
    let pages = (old.items[*first].page, new.items[*other].page);
    found.push(Ruled { rule, items: (*first, *other), pages, before: said.0, after: said.1 });
    links.join_numbers(before, after, keeps);
}

/// Leaves out a full stop or the like that stands behind both.
fn trimmed(mut before: String, mut after: String) -> (String, String) {
    while let (Some(sign), Some(other)) = (before.chars().next_back(), after.chars().next_back()) {
        if sign != other || !".,;: ".contains(sign) {
            break;
        }
        before.pop();
        after.pop();
    }
    (before.trim_end().to_owned(), after.trim_end().to_owned())
}

/// The words without the signs around them.
fn said(rule: Rule, side: &Side<'_>, words: &[usize]) -> String {
    let all = words.iter().map(|item| text(side, *item)).collect::<Vec<_>>().join(" ");
    let bare = match rule {
        Rule::PageNumbers => parts(&all).1,
        Rule::Citations => all.find('[').zip(all.rfind(']')).map_or("", |(from, to)| &all[from..=to]),
        Rule::References | Rule::ListNumbers => "",
    };
    if bare.is_empty() { all } else { bare.to_owned() }
}

pub fn text<'a>(side: &Side<'a>, item: usize) -> &'a str {
    side.word(item).map_or("", |word| word.text.as_str())
}

/// A word as what stands before its first letter or digit, that up to its last one, and the rest.
pub fn parts(text: &str) -> (&str, &str, &str) {
    let inside = |sign: char| sign.is_alphanumeric();
    let Some(from) = text.find(inside) else { return (text, "", "") };
    let to = text
        .char_indices()
        .rev()
        .find(|(_, sign)| inside(*sign))
        .map_or(from, |(at, sign)| at + sign.len_utf8());
    (&text[..from], &text[from..to], &text[to..])
}

/// Where the link at a word leads.
pub fn target<'d>(document: &'d Document, side: &Side<'_>, item: usize) -> Option<&'d Target> {
    let item = &side.items[item];
    let (x, y) =
        (f32::midpoint(item.area.left, item.area.right), f32::midpoint(item.area.top, item.area.bottom));
    let links = document.pages.get(item.page)?.links.iter();
    let holds = |area: &difftych_model::Rect| {
        (area.left..=area.right).contains(&x) && (area.top..=area.bottom).contains(&y)
    };
    links.filter(|link| holds(&link.area)).map(|link| &link.target).next()
}

/// The notes for two pages, one for each rule.
pub fn notes(ruled: &[Ruled], (i, j): (usize, usize), pairs: &BTreeSet<(usize, usize)>) -> Vec<Note> {
    let here = |one: &&Ruled| one.pages == (i, j) || one.pages.1 == j && !pairs.contains(&one.pages);
    let mut of_rule: BTreeMap<Rule, Vec<Number>> = BTreeMap::new();
    for one in ruled.iter().filter(here) {
        let numbers = of_rule.entry(one.rule).or_default();
        let number = (one.before.clone(), one.after.clone());
        if !numbers.contains(&number) {
            numbers.push(number);
        }
    }
    of_rule.into_iter().map(|(rule, numbers)| note(rule, numbers, Vec::new())).collect()
}

/// `pages` are from 1, for a note of the whole result.
fn note(rule: Rule, numbers: Vec<Number>, pages: Vec<usize>) -> Note {
    let (code, what) = match rule {
        Rule::PageNumbers => ("renumbered", "page numbers moved on"),
        Rule::Citations => ("renumbered", "citations have other numbers"),
        Rule::References => ("reference-resolved", "references were filled in or lost"),
        Rule::ListNumbers => ("renumbered", "numbers of a list counted on"),
    };
    let named = numbers.iter().take(NAMED).map(|(old, new)| format!("{old} → {new}"));
    let mut text = match pages.len() {
        0 => what.to_owned(),
        1 => format!("{what} (1 page)"),
        count => format!("{what} ({count} pages)"),
    };
    text = format!("{text}: {}", named.collect::<Vec<_>>().join(", "));
    if numbers.len() > NAMED {
        text = format!("{text} and {} more", numbers.len() - NAMED);
    }
    let (before, after) = numbers.into_iter().unzip();
    Note {
        code,
        text,
        before: Some(Value::List(before)),
        after: Some(Value::List(after)),
        pages,
        rule: Some(rule),
        ..Note::default()
    }
}

/// Pages on which nothing but such numbers differs. They are told in one note for each rule.
#[derive(Default)]
pub struct Quiet {
    /// The numbers and the pages with them.
    of_rule: BTreeMap<Rule, (Vec<Number>, Vec<usize>)>,
}

impl Quiet {
    /// Whether all notes of a page are about such numbers.
    pub fn is_only(notes: &[Note]) -> bool {
        notes.iter().all(|note| note.rule.is_some())
    }

    /// Takes the notes of the later page, from 1.
    pub fn add(&mut self, page: usize, notes: Vec<Note>) {
        for note in notes {
            let (Some(rule), Some(Value::List(before)), Some(Value::List(after))) =
                (note.rule, note.before, note.after)
            else {
                continue;
            };
            let (numbers, pages) = self.of_rule.entry(rule).or_default();
            if pages.last() != Some(&page) {
                pages.push(page);
            }
            numbers.extend(before.into_iter().zip(after));
        }
    }

    pub fn notes(self) -> impl Iterator<Item = Note> {
        self.of_rule.into_iter().map(|(rule, (numbers, pages))| {
            let mut seen = BTreeSet::new();
            let once = numbers.into_iter().filter(|number| seen.insert(number.clone())).collect();
            note(rule, once, pages)
        })
    }
}
