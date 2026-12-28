//! The numbers of a table of contents that only count on, whether its entries are links or not. No single
//! number tells this without a link, but the list does: its numbers go up from line to line, and behind a new
//! entry, or behind a chapter that got longer, all of them moved by the same.

use super::super::links::Links;
use super::super::noise::{Facts, parts, text};
use super::Names;
use crate::result::Sides;

/// A list has at least so many lines, before or after. Fewer numbers go up by chance.
const LIST: usize = 3;
/// So many entries one after the other that moved by the same count on, even if none was added before them.
const TOGETHER: usize = 2;

/// An entry that both documents have.
struct Kept {
    /// Its line in each document.
    lines: (usize, usize),
    /// The words with its number.
    words: (usize, usize),
    /// By how much the number went up.
    by: i64,
}

/// The numbers that only count on, before and after.
pub fn moved_on(links: &Links<'_, '_>, facts: &Facts<'_>, names: &Sides<Names>) -> Vec<(usize, usize)> {
    let (old, new) = (links.sides.before, links.sides.after);
    let entries = facts.entries;
    let numbers = Sides {
        before: entries.before.iter().map(|word| number(text(old, (*word)?))).collect::<Vec<_>>(),
        after: entries.after.iter().map(|word| number(text(new, (*word)?))).collect::<Vec<_>>(),
    };
    let lists = Sides { before: lists(&numbers.before), after: lists(&numbers.after) };
    let kept = entries.pairs.iter().filter_map(|(i, j)| {
        let is_long = lists.before[*i].1.max(lists.after[*j].1) >= LIST;
        let by = numbers.after[*j]? - numbers.before[*i]?;
        let words = (entries.before[*i]?, entries.after[*j]?);
        is_long.then_some(Kept { lines: (*i, *j), words, by })
    });
    let kept: Vec<Kept> = kept.collect();
    let are_partners = |one: &Kept| {
        let name = |side, word| parts(text(side, word)).1;
        let pages = names.before.pages.get(name(old, one.words.0));
        let others = names.after.pages.get(name(new, one.words.1));
        pages.zip(others).is_some_and(|(pages, others)| {
            pages.iter().any(|i| others.iter().any(|j| facts.partners.contains(&(*i, *j))))
        })
    };
    let one_list = |a: &Kept, b: &Kept| {
        lists.before[a.lines.0] == lists.before[b.lines.0]
            && lists.after[a.lines.1] == lists.after[b.lines.1]
            && a.lines.1 < b.lines.1
    };
    let list_of = |one: &Kept| (lists.before[one.lines.0].0, lists.after[one.lines.1].0);
    let mut found = Vec::new();
    for list in kept.chunk_by(one_list) {
        let starts = list_of(&list[0]);
        let runs: Vec<&[Kept]> = list.chunk_by(|a, b| a.by == b.by).collect();
        for (n, run) in runs.iter().enumerate().filter(|(_, run)| run[0].by != 0) {
            let above = n.checked_sub(1).and_then(|n| runs[n].last());
            // The lines between this entry and the one above it that only one document has.
            let from = above.map_or(starts, |above| (above.lines.0 + 1, above.lines.1 + 1));
            let (gone, come) = (run[0].lines.0 > from.0, run[0].lines.1 > from.1);
            let has_cause = if run[0].by > 0 { come } else { gone };
            // What a new entry pushes on does not come back in the next line.
            let goes_on = runs.get(n + 1).is_none_or(|next| next[0].by.signum() == run[0].by.signum());
            let is_together = run.len() >= TOGETHER;
            if is_together && (has_cause || above.is_some())
                || has_cause && goes_on
                || run.iter().all(are_partners)
            {
                found.extend(run.iter().map(|one| one.words));
            }
        }
    }
    found.retain(|(before, after)| {
        let (a, b) = (parts(text(old, *before)), parts(text(new, *after)));
        (a.0, a.2) == (b.0, b.2) && links.same_writing(*before, *after, false)
    });
    found
}

/// A mere number. Prices such as "2.40" are none.
fn number(text: &str) -> Option<i64> {
    let name = parts(text).1;
    name.chars().all(|sign| sign.is_ascii_digit()).then(|| name.parse().ok())?
}

/// The list of each line, as its first line and how many it has. A list ends where a number is smaller than
/// the one above it, or where there is none.
fn lists(numbers: &[Option<i64>]) -> Vec<(usize, usize)> {
    let goes_on = |a: &Option<i64>, b: &Option<i64>| a.zip(*b).is_some_and(|(a, b)| a <= b);
    let mut found = Vec::new();
    for list in numbers.chunk_by(goes_on) {
        found.extend(vec![(found.len(), list.len()); list.len()]);
    }
    found
}
