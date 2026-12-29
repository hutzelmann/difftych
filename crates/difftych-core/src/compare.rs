//! One comparison from the start to the end.

use std::collections::BTreeMap;

use difftych_model::{Digest, Document, Page};

use crate::facts::{self, Partners};
use crate::levels::{self, Belong, Findings, Part, Quiet};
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
    ListNumbers,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// In pt. What moved by less counts as unchanged, unless it got another place among its neighbours.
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
        let mut known = Known::new(&before.digests, &after.digests, &settings.pairs);
        let documents = Sides { before: &before.document, after: &after.document };
        known.also_read(&facts::links::to_read(&documents, &known.all_equal()));
        Self { sides: Sides { before, after }, settings, known }
    }

    /// The pages [`Plan::compare`] needs, from 0 and in order.
    pub fn to_read(&self) -> &Sides<Vec<usize>> {
        self.known.to_read()
    }

    /// Equal pages, before and after from 0, that should be read too once those of [`Plan::to_read`] are
    /// known. Seldom any.
    pub fn also_to_read(&self, before: &Pages, after: &Pages) -> Sides<Vec<usize>> {
        let mut more = Sides::default();
        let documents = Sides { before: &self.sides.before.document, after: &self.sides.after.document };
        if !levels::need_more(documents, before, after, self.settings) {
            return more;
        }
        for (i, j) in self.known.all_equal() {
            if !before.contains_key(&i) {
                more.before.push(i);
            }
            if !after.contains_key(&j) {
                more.after.push(j);
            }
        }
        more
    }

    /// The pages [`Plan::compare_named`] needs, from 0 and in order. `None` when they are not much fewer than
    /// those of [`Plan::to_read`].
    pub fn for_named(&self) -> Option<Sides<Vec<usize>>> {
        self.known.for_named()
    }

    /// Only the named pairs, by the pages of [`Plan::for_named`]. A pair that is not in the answer has no
    /// difference. `None` when a rule needs pages that are not there: then only [`Plan::compare`] can tell.
    pub fn compare_named(&self, before: &Pages, after: &Pages) -> Option<Comparison> {
        let part = Part::new(&self.settings.pairs, self.known.all_equal());
        let mut pages = self.compare_as(before, after, Some(&part)).pages;
        let is_named = |pair: &PagePair| {
            let pages = pair.before.zip(pair.after);
            pages.is_some_and(|(i, j)| self.settings.pairs.contains(&[i - 1, j - 1]))
        };
        pages.retain(is_named);
        (!part.is_lacking()).then(|| Comparison { pages, ..Comparison::default() })
    }

    pub fn compare(&self, before: &Pages, after: &Pages) -> Comparison {
        self.compare_as(before, after, None)
    }

    /// `part` is given when not all pages are there that a comparison needs.
    fn compare_as(&self, before: &Pages, after: &Pages, part: Option<&Part>) -> Comparison {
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
        let partners: Partners = matched.pairs.iter().map(|pair| (pair.before, pair.after)).collect();
        let documents = Sides { before: &self.sides.before.document, after: &self.sides.after.document };
        let known = (documents, &Belong { all: &partners, part });
        let (findings, notes) = levels::compare(&differ, &single, (before, after), known, self.settings);
        let mut findings: BTreeMap<(usize, usize), Findings> = differ.into_iter().zip(findings).collect();
        comparison.notes = notes;
        let mut quiet = Quiet::default();
        let mut fields = facts::fields::compare(&documents, &partners, &single);
        for Matched { before: i, after: j, moved, .. } in &matched.pairs {
            let Findings { regions, notes } = findings.remove(&(*i, *j)).unwrap_or_default();
            let brightest = regions.before.iter().chain(&regions.after).map(|region| region.level).max();
            let fields = fields.take(Some(*i), Some(*j));
            let pair = PagePair {
                before: Some(i + 1),
                after: Some(j + 1),
                status: brightest.map_or(Status::Unchanged, Status::from),
                moved: *moved,
                follows: None,
                size: self.sizes(Some(*i), Some(*j)),
                notes: [self.notes(*i, *j), notes, facts::notes(before.get(i), after.get(j)), fields]
                    .concat(),
                regions,
            };
            add(&mut comparison, pair, &mut quiet);
        }
        comparison.notes.extend(quiet.notes());
        self.lists(&mut comparison, (before, after), &partners, &single);
        let read = Sides { before, after };
        let mut alone = |before: Option<usize>, after: Option<usize>, status, follows| {
            let (old, new) =
                (before.and_then(|i| read.before.get(&i)), after.and_then(|j| read.after.get(&j)));
            PagePair {
                before: before.map(|page| page + 1),
                after: after.map(|page| page + 1),
                status,
                moved: false,
                follows,
                size: self.sizes(before, after),
                notes: [facts::notes(old, new), fields.take(before, after)].concat(),
                regions: Sides::default(),
            }
        };
        let removed = matched.removed.iter();
        comparison
            .pages
            .extend(removed.map(|(i, follows)| alone(Some(*i), None, Status::Removed, Some(*follows))));
        let added = matched.added.iter();
        comparison.pages.extend(added.map(|j| alone(None, Some(*j), Status::Added, None)));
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

    /// Fills in what has no place on a page.
    fn lists(
        &self,
        comparison: &mut Comparison,
        (before, after): (&Pages, &Pages),
        partners: &Partners,
        alone: &Sides<Vec<usize>>,
    ) {
        let (old, new) = (&self.sides.before.document, &self.sides.after.document);
        let documents = facts::links::Documents {
            documents: Sides { before: old, after: new },
            pages: Sides { before, after },
        };
        comparison.links = documents.compare(partners, alone);
        comparison.outline = facts::outline::compare(&old.bookmarks, &new.bookmarks, partners);
        comparison.metadata = facts::metadata::compare(&old.metadata, &new.metadata);
        // Only another way of building the pages is worth a note.
        let digests = Sides { before: &self.sides.before.digests, after: &self.sides.after.digests };
        if partners.iter().any(|(i, j)| digests.before[*i] != digests.after[*j]) {
            comparison.notes.extend(facts::metadata::other_program(&old.metadata, &new.metadata));
        }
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

/// Puts a pair into the runs when there is nothing to say about it, or only that numbers counted on,
/// which `quiet` tells for all pages at once. Pairs come in the order of the later pages.
fn add(comparison: &mut Comparison, pair: PagePair, quiet: &mut Quiet) {
    let is_quiet = pair.status == Status::Unchanged && !pair.moved && Quiet::is_only(&pair.notes);
    let (true, Some(before), Some(after)) = (is_quiet, pair.before, pair.after) else {
        comparison.pages.push(pair);
        return;
    };
    quiet.add(after, pair.notes);
    let goes_on = |run: &&mut Run| (run.before + run.count, run.after + run.count) == (before, after);
    match comparison.unchanged.last_mut().filter(goes_on) {
        Some(run) => run.count += 1,
        None => comparison.unchanged.push(Run { before, after, count: 1 }),
    }
}
