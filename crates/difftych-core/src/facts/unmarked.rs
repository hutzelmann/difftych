//! What differs on a page and has no mark there: text nobody sees, text beyond the edge, and content
//! that could not be read.

use std::collections::BTreeMap;

use difftych_model::{Content, Page, Problem, Word};

use crate::result::{Note, Value};

/// How far a letter may stand over the edge before a part of it is missing to the reader, in pt.
const OVER: f32 = 1.0;
/// How far from the page text was put away on purpose, in pt. Beamer writes what a step still covers some
/// 2000 pt beside the slide; a later step shows it and has the mark.
const AWAY: f32 = 1000.0;
/// Longer texts are cut in what people read.
const LONGEST: usize = 80;

/// The notes for two versions of a page, or for a page without a partner.
pub fn notes(before: Option<&Page>, after: Option<&Page>) -> Vec<Note> {
    let mut notes = Vec::new();
    if let (Some(before), Some(after)) = (before, after) {
        notes.extend(hidden_text(before, after));
        notes.extend(outside(before, after));
    }
    notes.extend(damaged(before, after));
    notes
}

/// Text that a program finds and a reader does not.
fn hidden_text(before: &Page, after: &Page) -> Option<Note> {
    let hidden = |word: &&Word, page: &Page| word.hidden && !is_over(word, page);
    let words = |page: &Page| -> Vec<String> {
        page.words.iter().filter(|word| hidden(word, page)).map(|word| word.text.clone()).collect()
    };
    let (old, new) = (words(before), words(after));
    let (gone, come) = (without(&old, &new), without(&new, &old));
    let text = match (&gone[..], &come[..]) {
        ([], []) => return None,
        ([], come) => format!("text that cannot be seen was added: {}", short(come)),
        (gone, []) => format!("text that cannot be seen was removed: {}", short(gone)),
        (gone, come) => format!("text that cannot be seen changed: {} → {}", short(gone), short(come)),
    };
    Some(Note { code: "hidden-text", text, before: value(&gone), after: value(&come), ..Note::default() })
}

/// Text that now runs over the edge. The whole of it is named, also what still can be seen, but nothing
/// that was put away.
fn outside(before: &Page, after: &Page) -> Option<Note> {
    let words = |page: &Page| -> Vec<String> {
        let near = page.drawing.frame.grown(AWAY);
        let runs_over = |word: &&Word| is_over(word, page) && word.ink.intersection(&near).is_some();
        page.words.iter().filter(runs_over).map(|word| word.text.clone()).collect()
    };
    let come = without(&words(after), &words(before));
    (!come.is_empty()).then(|| Note {
        code: "text-outside-page",
        text: format!("text runs over the edge of the page: {}", short(&come)),
        after: value(&come),
        ..Note::default()
    })
}

/// Whether letters of a word stand beyond the edge of the page.
fn is_over(word: &Word, page: &Page) -> bool {
    let frame = page.drawing.frame.grown(OVER);
    let elements = word.elements.iter().map(|index| &page.drawing.elements[*index as usize]);
    elements.filter(|element| matches!(element.content, Content::Glyph(_))).any(|element| {
        let ink = element.ink;
        ink.width() > 0.0 && ink.height() > 0.0 && !frame.contains(&ink, 0.0)
    })
}

/// The words of a text that the other one lacks, in their order.
fn without(words: &[String], other: &[String]) -> Vec<String> {
    let mut left: BTreeMap<&str, usize> = BTreeMap::new();
    other.iter().for_each(|word| *left.entry(word).or_default() += 1);
    let mut found = words.to_vec();
    found.retain(|word| match left.get_mut(word.as_str()) {
        Some(count) if *count > 0 => {
            *count -= 1;
            false
        }
        _ => true,
    });
    found
}

fn value(words: &[String]) -> Option<Value> {
    (!words.is_empty()).then(|| Value::Text(words.join(" ")))
}

pub(super) fn short(words: &[String]) -> String {
    let text = words.join(" ");
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// The page may show more than was compared.
fn damaged(before: Option<&Page>, after: Option<&Page>) -> Option<Note> {
    let problems = |page: Option<&Page>| -> Vec<String> {
        let mut problems: Vec<Problem> = page.map(|page| page.problems.clone()).unwrap_or_default();
        problems.sort_unstable();
        problems.dedup();
        problems.iter().map(ToString::to_string).collect()
    };
    let (old, new) = (problems(before), problems(after));
    let side = |name: &str, problems: &[String]| {
        (!problems.is_empty()).then(|| format!("{name}: {}", problems.join(", ")))
    };
    let parts: Vec<String> = [side("before", &old), side("after", &new)].into_iter().flatten().collect();
    let list = |problems: Vec<String>| (!problems.is_empty()).then_some(Value::List(problems));
    (!parts.is_empty()).then(|| Note {
        code: "damaged-content",
        text: format!("not all of the page could be compared; {}", parts.join("; ")),
        before: list(old),
        after: list(new),
        ..Note::default()
    })
}
