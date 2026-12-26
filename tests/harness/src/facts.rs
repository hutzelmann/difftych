//! What a result says in words: notes, links, bookmarks and metadata.

use serde::Deserialize;

use crate::outcome::{Entry, Note};

/// A note a case expects: its code, or a table with more.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum NoteWanted {
    Code(String),
    Full(NoteTable),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteTable {
    pub code: String,
    /// A part of the note's text.
    pub text: Option<String>,
    pub by: Option<[f64; 2]>,
    pub rule: Option<String>,
    /// Exactly these later pages, in order.
    pub pages: Option<Vec<usize>>,
    /// Exactly this text, or these texts in order.
    pub before: Option<Texts>,
    pub after: Option<Texts>,
    /// The place of a form field.
    #[serde(rename = "box")]
    pub area: Option<[f64; 4]>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Texts {
    One(String),
    List(Vec<String>),
}

/// A link, bookmark or metadata entry that differs. What a case leaves out is not compared.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub status: Option<String>,
    pub field: Option<String>,
    pub text: Option<String>,
    pub page: Option<PageWanted>,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// The page of an entry: one number for every side it exists on, or a number for each side.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged, expecting = "a page is a number or { before = 4, after = 5 }")]
pub enum PageWanted {
    Same(usize),
    Each(EachPage),
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EachPage {
    pub before: Option<usize>,
    pub after: Option<usize>,
}

impl PageWanted {
    fn fits(self, entry: &Entry) -> bool {
        let Some(page) = entry.page else { return false };
        match self {
            Self::Each(each) => {
                let same = |wanted: Option<usize>, got| wanted.is_none() || wanted == got;
                same(each.before, page.before) && same(each.after, page.after)
            }
            Self::Same(wanted) => {
                // A side may lack the page only where the entry has no value either.
                let same = |got: Option<usize>, value: &Option<String>| {
                    got.map_or(value.is_none(), |got| got == wanted)
                };
                (page.before.is_some() || page.after.is_some())
                    && same(page.before, &entry.before)
                    && same(page.after, &entry.after)
            }
        }
    }
}

/// The shift fits within `tolerance`.
pub fn same_shift(wanted: [f64; 2], got: Option<[f64; 2]>, tolerance: f64) -> bool {
    got.is_some_and(|got| wanted.iter().zip(got).all(|(a, b)| (a - b).abs() <= tolerance))
}

/// Compares notes regardless of order; exactly the expected ones must be there.
pub fn check_notes(wanted: &[NoteWanted], got: &[Note], tolerance: f64) -> Vec<String> {
    let fits = |wanted: &NoteWanted, note: &Note| match wanted {
        NoteWanted::Code(code) => *code == note.code,
        NoteWanted::Full(table) => {
            table.code == note.code
                && table.text.as_ref().is_none_or(|text| note.text.contains(text))
                && table.by.is_none_or(|by| same_shift(by, note.by, tolerance))
                && (table.rule.is_none() || table.rule == note.rule)
                && table.pages.as_ref().is_none_or(|pages| *pages == note.pages)
                && same_texts(table.before.as_ref(), note.before.as_ref())
                && same_texts(table.after.as_ref(), note.after.as_ref())
                && table.area.is_none_or(|area| same_place(area, note.area))
        }
    };
    check_list("note", wanted, got, fits)
}

fn same_texts(wanted: Option<&Texts>, got: Option<&serde_json::Value>) -> bool {
    wanted.is_none_or(|wanted| {
        got.is_some_and(|got| match wanted {
            Texts::One(text) => got == text,
            Texts::List(texts) => *got == serde_json::json!(texts),
        })
    })
}

/// Expected boxes are read from the pages, so half a pt does not count.
fn same_place(wanted: [f64; 4], got: Option<[f64; 4]>) -> bool {
    got.is_some_and(|got| wanted.iter().zip(got).all(|(a, b)| (a - b).abs() <= 0.5))
}

/// Compares links, bookmarks or metadata in the same way.
pub fn check_facts(kind: &str, wanted: &[Fact], got: &[Entry]) -> Vec<String> {
    let same = |a: &Option<String>, b: &Option<String>| a.is_none() || a == b;
    let fits = |a: &Fact, b: &Entry| {
        same(&a.status, &b.status)
            && same(&a.field, &b.field)
            && same(&a.text, &b.text)
            && a.page.is_none_or(|page| page.fits(b))
            && same(&a.before, &b.before)
            && same(&a.after, &b.after)
    };
    check_list(kind, wanted, got, fits)
}

fn check_list<W: std::fmt::Debug, G: std::fmt::Debug>(
    kind: &str,
    wanted: &[W],
    got: &[G],
    fits: impl Fn(&W, &G) -> bool,
) -> Vec<String> {
    let mut left: Vec<&G> = got.iter().collect();
    let mut failures = Vec::new();
    for want in wanted {
        match left.iter().position(|item| fits(want, item)) {
            Some(i) => drop(left.remove(i)),
            None => failures.push(format!("no {kind} fits {want:?}")),
        }
    }
    failures.extend(left.iter().map(|item| format!("{kind} not expected: {item:?}")));
    failures
}
