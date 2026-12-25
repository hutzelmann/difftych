//! Which page of the earlier document belongs to which page of the later one.
//!
//! Page numbers, printed or not, labels and bookmarks have no say, and neither have headers and
//! footers. In this order:
//!
//! 1. pairs the caller names,
//! 2. long runs of pages with equal digests; none of these is read,
//! 3. other equal pages, and pages with most of their content in common: those that keep their
//!    order, then the others; a page with an equal partner, or with the only one that is equal but
//!    for headers and footers, meets no other one,
//! 4. of what is left between two pairs: pages with less in common, or with the same title,
//! 5. pages that were split or merged.

mod chain;
mod content;
mod known;
mod places;
mod running;
mod same;

use std::collections::{BTreeMap, BTreeSet};

use chain::{Fit, gap, heaviest};
use content::{Contents, Library, Likeness, Vocabulary, without};
pub use known::Known;
pub use running::Running;

use crate::compare::Pages;
use crate::result::Sides;

/// Two versions of a page, from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Matched {
    pub before: usize,
    pub after: usize,
    /// It stands at another place in the document.
    pub moved: bool,
    /// How many words and drawings both hold, without headers and footers.
    pub shared: usize,
}

/// Every page of both documents.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Matching {
    /// In the order of the later pages.
    pub pairs: Vec<Matched>,
    /// Each with the later page it would follow, that one from 1 and 0 for the start.
    pub removed: Vec<(usize, usize)>,
    pub added: Vec<usize>,
}

/// So much in common makes two pages versions of each other wherever they stand.
const ALIKE: f64 = 0.6;
/// So much is enough when they alone have the same title.
const ENTITLED: f64 = 0.25;
/// So much is enough when they also stand at the same place among the other pages.
const RELATED: f64 = 0.38;
/// So much of a page must come from another one to be a part that was split off.
const SPLIT: f64 = 0.5;
/// So many later pages between two pairs are looked at for each earlier one.
const MOST_BESIDE: usize = 64;
/// Decides between equally good partners: the nearer one.
const NEARER: f64 = 1e-6;

pub fn matched(known: &Known, before: &Pages, after: &Pages) -> Matching {
    let mut vocabulary = Vocabulary::default();
    let mut running = Running::default();
    for pages in [before, after] {
        running.add(pages);
    }
    let mut read = |pages: &Pages| -> BTreeMap<usize, Contents> {
        pages.iter().map(|(number, page)| (*number, vocabulary.read(page, &running))).collect()
    };
    let contents = Sides { before: read(before), after: read(after) };
    let mut matcher = Matcher::new(known, &contents, &vocabulary);
    let likenesses = matcher.likenesses();
    matcher.alike(&likenesses);
    matcher.related(&likenesses);
    let parts = matcher.parts();
    matcher.finish(parts)
}

struct Matcher<'a> {
    known: &'a Known,
    contents: &'a Sides<BTreeMap<usize, Contents>>,
    library: Library<'a>,
    /// Pairs in the order of both documents.
    chain: Vec<Fit>,
    /// Those that break this order.
    others: Vec<(usize, usize)>,
    /// Pages without a partner so far.
    free: Sides<BTreeSet<usize>>,
}

impl<'a> Matcher<'a> {
    fn new(
        known: &'a Known,
        contents: &'a Sides<BTreeMap<usize, Contents>>,
        vocabulary: &Vocabulary,
    ) -> Self {
        let all = |pages: &'a BTreeMap<usize, Contents>| {
            pages.iter().map(|(number, page)| (*number, page)).collect()
        };
        Self {
            known,
            contents,
            library: Library::new(all(&contents.before), all(&contents.after), vocabulary),
            chain: known
                .equal
                .iter()
                .map(|(before, after)| Fit { before: *before, after: *after, weight: 1.0 })
                .collect(),
            others: Vec::new(),
            free: known.free.clone(),
        }
    }

    fn is_free(&self, before: usize, after: usize) -> bool {
        self.free.before.contains(&before) && self.free.after.contains(&after)
    }

    fn take(&mut self, before: usize, after: usize) {
        self.free.before.remove(&before);
        self.free.after.remove(&after);
    }

    fn is_blank(&self, before: usize) -> bool {
        self.contents.before.get(&before).is_none_or(Contents::is_blank)
    }

    /// How much free pages have in common; equal ones all. A page that has an equal partner meets no
    /// other one, however alike and wherever that partner stands.
    fn likenesses(&self) -> Vec<Likeness> {
        let mut found = self.library.likenesses();
        let mut taken = self.known.with_equal();
        let same = same::only_partners(self.contents, &self.free);
        taken.before.extend(same.iter().map(|(before, _)| *before));
        taken.after.extend(same.iter().map(|(_, after)| *after));
        found.retain(|one| {
            self.is_free(one.before, one.after)
                && !taken.before.contains(&one.before)
                && !taken.after.contains(&one.after)
                && !self.known.are_equal(one.before, one.after)
        });
        let titles = self.own_titles();
        for one in &mut found {
            if one.common >= ENTITLED && titles.contains(&(one.before, one.after)) {
                one.common = one.common.max(ALIKE);
                one.worth = one.worth.max(ALIKE);
            }
        }
        let whole = |before, after| Likeness { before, after, common: 1.0, worth: 1.0 };
        let equal = self.known.equal_pairs().into_iter().filter(|fit| !self.is_blank(fit.before));
        found.extend(equal.map(|fit| whole(fit.before, fit.after)));
        let same = same.into_iter().filter(|(before, after)| !self.known.are_equal(*before, *after));
        found.extend(same.map(|(before, after)| whole(before, after)));
        // Blank pages have nothing in common that could be counted.
        let blank = |pages: &BTreeMap<usize, Contents>, free: &BTreeSet<usize>| -> Vec<usize> {
            pages
                .iter()
                .filter(|(page, held)| held.is_blank() && free.contains(page))
                .map(|(page, _)| *page)
                .collect()
        };
        let after = blank(&self.contents.after, &self.free.after);
        for before in blank(&self.contents.before, &self.free.before) {
            found.extend(after.iter().map(|after| whole(before, *after)));
        }
        found
    }

    /// Pages whose title no other page of their document has, with the page of the same title.
    fn own_titles(&self) -> BTreeSet<(usize, usize)> {
        let titles = |pages: &'a BTreeMap<usize, Contents>| {
            let mut found: BTreeMap<&'a str, Vec<usize>> = BTreeMap::new();
            for (number, page) in pages {
                if let Some(title) = &page.title {
                    found.entry(title).or_default().push(*number);
                }
            }
            found
        };
        let after = titles(&self.contents.after);
        let pairs = titles(&self.contents.before).into_iter().filter_map(|(title, before)| {
            match (before.as_slice(), after.get(title)?.as_slice()) {
                ([before], [after]) => Some((*before, *after)),
                _ => None,
            }
        });
        pairs.collect()
    }

    /// Adds the heaviest pairs that fit between those there are.
    fn extend_chain(&mut self, mut fits: Vec<Fit>) {
        fits.retain(|fit| {
            self.is_free(fit.before, fit.after)
                && gap(&self.chain, fit.before, |fit| fit.before)
                    == gap(&self.chain, fit.after, |fit| fit.after)
        });
        for fit in heaviest(&fits) {
            self.take(fit.before, fit.after);
            self.chain.push(fit);
        }
        self.chain.sort_by_key(|fit| fit.before);
    }

    /// Pages with most of their content in common, first in order and then wherever they are.
    fn alike(&mut self, likenesses: &[Likeness]) {
        let mut alike: Vec<Likeness> = likenesses.iter().filter(|one| one.common >= ALIKE).copied().collect();
        let fit = |one: &Likeness| {
            // The steps of a slide have much in common. Equal pages must win against several of
            // them that would fit too.
            let weight = one.worth.powi(8) * if self.is_blank(one.before) { 0.01 } else { 1.0 };
            Fit {
                before: one.before,
                after: one.after,
                weight: weight + self.nearness(one.before, one.after),
            }
        };
        let fits = alike.iter().map(fit).collect();
        self.extend_chain(fits);
        // A blank page looks like any other, so nobody can tell that it moved.
        alike.retain(|one| self.is_free(one.before, one.after) && !self.is_blank(one.before));
        alike.sort_by(|a, b| {
            let far = |one: &Likeness| one.before.abs_diff(one.after);
            b.worth
                .total_cmp(&a.worth)
                .then(far(a).cmp(&far(b)))
                .then((a.before, a.after).cmp(&(b.before, b.after)))
        });
        for one in alike {
            if self.is_free(one.before, one.after) {
                self.take(one.before, one.after);
                self.others.push((one.before, one.after));
            }
        }
    }

    /// A little weight for pages at the same distance from the pair before them.
    fn nearness(&self, before: usize, after: usize) -> f64 {
        let last = |page: usize, side: fn(&Fit) -> usize| {
            let gap = gap(&self.chain, page, side);
            page - gap.checked_sub(1).map_or(0, |last| side(&self.chain[last]))
        };
        let far = last(before, |fit| fit.before).abs_diff(last(after, |fit| fit.after));
        NEARER / (1.0 + far as f64)
    }

    /// Pages that stand at the same place among the others and have less in common, the same title,
    /// or both no text by which they could be told apart.
    fn related(&mut self, likenesses: &[Likeness]) {
        // What they have in common, and their worth, which decides between several partners.
        let mut found: BTreeMap<(usize, usize), (f64, f64)> =
            likenesses.iter().map(|one| ((one.before, one.after), (one.common, one.worth))).collect();
        for before in &self.free.before {
            let gap = gap(&self.chain, *before, |fit| fit.before);
            let start = gap.checked_sub(1).map(|last| &self.chain[last]);
            // Titles repeat and drawings look alike, so only pages about as far on are looked at.
            let far = before - start.map_or(0, |last| last.before + 1);
            let from = start.map_or(0, |last| last.after + 1) + far.saturating_sub(MOST_BESIDE / 2);
            let to = self.chain.get(gap).map_or(usize::MAX, |next| next.after);
            for after in self.free.after.range(from..to.max(from)).take(MOST_BESIDE) {
                let (Some(old), Some(new)) =
                    (self.contents.before.get(before), self.contents.after.get(after))
                else {
                    continue;
                };
                let same_title = old.title.is_some() && old.title == new.title;
                let only_drawn = |page: &Contents| page.words.is_empty() && !page.is_blank();
                if same_title || only_drawn(old) && only_drawn(new) {
                    let (common, worth) = found.entry((*before, *after)).or_default();
                    *common += RELATED;
                    *worth += RELATED;
                }
            }
        }
        let fits = found.into_iter().filter(|(_, (common, _))| *common >= RELATED);
        let fits = fits.map(|((before, after), (_, worth))| Fit {
            before,
            after,
            weight: worth + self.nearness(before, after),
        });
        let fits = fits.collect();
        self.extend_chain(fits);
    }

    /// Pages without a partner whose content comes from a page beside them that was split, or went
    /// to one that took it up.
    fn parts(&mut self) -> Vec<(usize, usize)> {
        let pairs: Vec<(usize, usize)> = self.chain.iter().map(|fit| (fit.before, fit.after)).collect();
        let split =
            parts(&self.library, &pairs, &mut self.free.after, (&self.contents.before, &self.contents.after));
        let turned: Vec<(usize, usize)> = pairs.iter().map(|(before, after)| (*after, *before)).collect();
        let merged = parts(
            &self.library,
            &turned,
            &mut self.free.before,
            (&self.contents.after, &self.contents.before),
        );
        split.into_iter().chain(merged.into_iter().map(|(after, before)| (before, after))).collect()
    }

    /// Equal pages share all they hold, and may not have been read.
    fn shared(&self, before: usize, after: usize) -> usize {
        if self.known.are_equal(before, after) {
            return usize::MAX;
        }
        let pages = self.contents.before.get(&before).zip(self.contents.after.get(&after));
        pages.map_or(0, |(old, new)| old.shared(new))
    }

    fn finish(mut self, parts: Vec<(usize, usize)>) -> Matching {
        let single: Vec<(usize, usize)> = self
            .chain
            .iter()
            .map(|fit| (fit.before, fit.after))
            .chain(std::mem::take(&mut self.others))
            .chain(self.known.named.iter().copied())
            .collect();
        // Which pages count as moved is a question of its own: the fewest that explain the order.
        let fit = |(before, after): &(usize, usize)| Fit { before: *before, after: *after, weight: 1.0 };
        let order = heaviest(&single.iter().map(fit).collect::<Vec<_>>());
        let moved = |(before, after): (usize, usize)| {
            let at = order.partition_point(|fit| fit.before < before);
            let below = order[..at].last().is_some_and(|fit| fit.after > after);
            let above =
                order[at..].iter().find(|fit| fit.before > before).is_some_and(|fit| fit.after < after);
            below || above
        };
        let mut pairs: Vec<Matched> = single
            .into_iter()
            .chain(parts)
            .map(|pair| Matched {
                before: pair.0,
                after: pair.1,
                moved: moved(pair),
                shared: self.shared(pair.0, pair.1),
            })
            .collect();
        pairs.sort_by_key(|pair| (pair.after, pair.before));
        pairs.dedup();
        // For each page of the order the last later page it is on.
        let mut ends: BTreeMap<usize, usize> = BTreeMap::new();
        for pair in pairs.iter().filter(|pair| !pair.moved) {
            let end = ends.entry(pair.before).or_default();
            *end = pair.after.max(*end);
        }
        let follows = |page: usize| ends.range(..page).next_back().map_or(0, |(_, after)| after + 1);
        let removed = self.free.before.iter().map(|page| (*page, follows(*page))).collect();
        Matching { pairs, removed, added: self.free.after.into_iter().collect() }
    }
}

/// Finds for free pages the page of the other document beside them that lost their content: `pairs`
/// go from that document to the one of the free pages.
fn parts(
    library: &Library<'_>,
    pairs: &[(usize, usize)],
    free: &mut BTreeSet<usize>,
    (whole, part): (&BTreeMap<usize, Contents>, &BTreeMap<usize, Contents>),
) -> Vec<(usize, usize)> {
    let mut partners: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    // What is left of each page after what its partners took.
    let mut rests: BTreeMap<usize, Vec<(u32, u32)>> = BTreeMap::new();
    for (from, to) in pairs {
        if let (Some(from_page), Some(to_page)) = (whole.get(from), part.get(to)) {
            partners.entry(*to).or_default().push(*from);
            rests.insert(*from, without(&from_page.words, &to_page.words));
        }
    }
    let mut found = Vec::new();
    // Forwards for pages behind their partner, one after another, then backwards.
    for step in [1isize, -1] {
        let mut pages: Vec<usize> = free.iter().copied().collect();
        if step < 0 {
            pages.reverse();
        }
        for page in pages {
            let Some(beside) = page.checked_add_signed(-step).and_then(|beside| partners.get(&beside)) else {
                continue;
            };
            let Some(contents) = part.get(&page) else { continue };
            let share = |from: &usize| library.contained(contents, &rests[from]);
            let best = beside.iter().copied().max_by(|a, b| share(a).total_cmp(&share(b)));
            if let Some(from) = best.filter(|from| share(from) >= SPLIT) {
                let rest = without(&rests[&from], &contents.words);
                rests.insert(from, rest);
                partners.entry(page).or_default().push(from);
                free.remove(&page);
                found.push((from, page));
            }
        }
    }
    found
}
