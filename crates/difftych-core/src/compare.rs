//! One comparison from the start to the end.

use std::collections::BTreeMap;

use difftych_model::{Digest, Document, Page};

use crate::levels::{self, Findings};
use crate::listing;
use crate::look;
use crate::pages::{self, Known, Matched};
use crate::result::{Comparison, Note, PagePair, Run, Sides, Status, Value};

/// What is known of a PDF before its pages are read.
#[derive(Debug, Clone, Default)]
pub struct Overview {
    pub document: Document,
    /// One for each page. Pages with equal digests look equal.
    pub digests: Vec<Option<Digest>>,
}

/// Pages that were read, by their number from 0.
pub type Pages = BTreeMap<usize, Page>;

/// A noise rule that can be switched off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    PageNumbers,
    Citations,
    References,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// In pt. What moved by less counts as unchanged.
    pub shift_limit: f32,
    /// The rules that are switched off.
    pub without: Vec<Rule>,
    /// Pages the caller says belong together, before and after, from 0. A page may be in several.
    pub pairs: Vec<[usize; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { shift_limit: 10.0, without: Vec::new(), pairs: Vec::new() }
    }
}

/// Knows which pages are equal and need not be read.
pub struct Plan<'a> {
    sides: Sides<&'a Overview>,
    settings: &'a Settings,
    known: Known,
}

impl<'a> Plan<'a> {
    pub fn new(before: &'a Overview, after: &'a Overview, settings: &'a Settings) -> Self {
        let known = Known::new(&before.digests, &after.digests, &settings.pairs);
        Self { sides: Sides { before, after }, settings, known }
    }

    /// The pages [`Plan::compare`] needs, from 0 and in order.
    pub fn to_read(&self) -> &Sides<Vec<usize>> {
        self.known.to_read()
    }

    pub fn compare(&self, before: &Pages, after: &Pages) -> Comparison {
        let matched = pages::matched(&self.known, before, after);
        let mut comparison = Comparison::default();
        let differ: Vec<(usize, usize)> = matched
            .pairs
            .iter()
            .map(|pair| (pair.before, pair.after))
            .filter(|(i, j)| !self.look_same(before.get(i), after.get(j), (*i, *j)))
            .collect();
        let single = Sides {
            before: matched.removed.iter().map(|(page, _)| *page).collect(),
            after: matched.added.clone(),
        };
        let (findings, notes) = levels::compare(&differ, &single, (before, after), self.settings);
        let mut findings: BTreeMap<(usize, usize), Findings> = differ.into_iter().zip(findings).collect();
        comparison.notes = notes;
        for Matched { before: i, after: j, moved, .. } in &matched.pairs {
            let Findings { regions, notes } = findings.remove(&(*i, *j)).unwrap_or_default();
            let brightest = regions.before.iter().chain(&regions.after).map(|region| region.level).max();
            let pair = PagePair {
                before: Some(i + 1),
                after: Some(j + 1),
                status: brightest.map_or(Status::Unchanged, Status::from),
                moved: *moved,
                follows: None,
                size: self.sizes(Some(*i), Some(*j)),
                notes: self.notes(*i, *j).into_iter().chain(notes).collect(),
                regions,
            };
            add(&mut comparison, pair);
        }
        let alone = |before, after, status, follows| PagePair {
            before,
            after,
            status,
            moved: false,
            follows,
            size: self.sizes(before.map(|page: usize| page - 1), after.map(|page: usize| page - 1)),
            notes: Vec::new(),
            regions: Sides::default(),
        };
        let removed = matched.removed.iter();
        comparison
            .pages
            .extend(removed.map(|(i, follows)| alone(Some(i + 1), None, Status::Removed, Some(*follows))));
        let added = matched.added.iter();
        comparison.pages.extend(added.map(|j| alone(None, Some(j + 1), Status::Added, None)));
        comparison
            .pages
            .sort_by_key(|pair| (pair.after.or(pair.follows), pair.status == Status::Removed, pair.before));
        let shared: BTreeMap<_, _> =
            matched.pairs.iter().map(|pair| ((pair.before + 1, pair.after + 1), pair.shared)).collect();
        comparison.pages = listing::best_first(std::mem::take(&mut comparison.pages), |pair| {
            pair.before.zip(pair.after).and_then(|pages| shared.get(&pages).copied()).unwrap_or(0)
        });
        comparison
    }

    /// The visible size of pages from 0.
    fn sizes(&self, before: Option<usize>, after: Option<usize>) -> Sides<Option<[f32; 2]>> {
        let size = |side: &Overview, page: Option<usize>| page.map(|page| side.document.pages[page].size);
        Sides { before: size(self.sides.before, before), after: size(self.sides.after, after) }
    }

    /// Pages that were not read are equal, as their digests say.
    fn look_same(&self, old: Option<&Page>, new: Option<&Page>, (i, j): (usize, usize)) -> bool {
        let digest = self.sides.before.digests[i];
        if digest.is_some() && digest == self.sides.after.digests[j] {
            return true;
        }
        old.zip(new).is_none_or(|(old, new)| look::same(&old.drawing, &new.drawing))
    }

    fn notes(&self, before: usize, after: usize) -> Vec<Note> {
        let size = |side: &Overview, page: usize| side.document.pages[page].size;
        let (old, new) = (size(self.sides.before, before), size(self.sides.after, after));
        // Sizes come from rounded numbers too; nobody sees a tenth of a pt.
        if old.iter().zip(new).all(|(old, new)| (old - new).abs() < 0.1) {
            return Vec::new();
        }
        let name = |[width, height]: [f32; 2]| format!("{width:.1} × {height:.1} pt");
        vec![Note {
            code: "page-size",
            text: format!("page size {} → {}", name(old), name(new)),
            before: Some(Value::Size(old)),
            after: Some(Value::Size(new)),
            ..Note::default()
        }]
    }
}

/// Puts a pair into the runs when there is nothing to say about it. Pairs come in the order of the
/// later pages.
fn add(comparison: &mut Comparison, pair: PagePair) {
    let quiet = pair.status == Status::Unchanged && !pair.moved && pair.notes.is_empty();
    let (true, Some(before), Some(after)) = (quiet, pair.before, pair.after) else {
        comparison.pages.push(pair);
        return;
    };
    let goes_on = |run: &&mut Run| (run.before + run.count, run.after + run.count) == (before, after);
    match comparison.unchanged.last_mut().filter(goes_on) {
        Some(run) => run.count += 1,
        None => comparison.unchanged.push(Run { before, after, count: 1 }),
    }
}
