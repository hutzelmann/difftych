//! Holds a result against the expectation of a case. Returns every difference, in words.

use std::collections::{BTreeMap, BTreeSet};

use crate::area::Place;
use crate::case::{Allowed, Loaded, OtherPages, Page, Side, Tolerance, pair_name};
use crate::facts::{check_facts, check_notes, same_shift};
use crate::geometry::{Rect, reach};
use crate::outcome::{Level, Outcome, Pair, Region, Status};
use crate::words::Word;

/// The widest insertion spot, in pt.
const SPOT_WIDTH: f64 = 3.0;

/// What `difftych compare` gave: its JSON, or its message when it failed.
pub type Answer = Result<Vec<u8>, String>;

/// Checks the answer for a case. The error lists all differences, one in a line.
pub fn check(loaded: &Loaded, answer: &Answer) -> Result<(), String> {
    let failures = match (&loaded.case.fails, answer) {
        (Some(wanted), Err(message)) if message.contains(wanted) => vec![],
        (Some(wanted), Err(message)) => vec![format!("the message lacks {wanted:?}: {message}")],
        (Some(_), Ok(_)) => vec!["the comparison should fail".into()],
        (None, Err(message)) => vec![format!("the comparison failed: {}", message.trim())],
        (None, Ok(json)) => match Outcome::read(json) {
            Ok(outcome) => check_outcome(loaded, &outcome),
            Err(error) => vec![error],
        },
    };
    if failures.is_empty() { Ok(()) } else { Err(failures.join("\n")) }
}

fn check_outcome(loaded: &Loaded, outcome: &Outcome) -> Vec<String> {
    let case = &loaded.case;
    let pairs = outcome.pairs();
    let mut failures = check_complete(outcome, &pairs);
    failures.extend(check_one_sided(&pairs));
    for page in &case.pages {
        let found = pairs.iter().find(|pair| (pair.before, pair.after) == (page.before, page.after));
        let found = found.map(|pair| check_page(loaded, page, pair));
        let texts = found.unwrap_or_else(|| vec!["the result has no such pair".into()]);
        failures.extend(texts.into_iter().map(|text| format!("{}: {text}", page.name())));
    }
    failures.extend(check_moved_groups(&case.moved_groups(), &pairs));
    if case.other_pages == OtherPages::Unchanged {
        failures.extend(check_other_pages(&case.pages, outcome, &pairs));
    }
    let document = &case.document;
    if let Some(notes) = &document.notes {
        failures.extend(check_notes(notes, &outcome.notes, case.tolerance.by));
    }
    let facts = [
        ("link", &document.links, &outcome.links),
        ("bookmark", &document.outline, &outcome.outline),
        ("metadata entry", &document.metadata, &outcome.metadata),
    ];
    for (kind, wanted, got) in facts {
        failures.extend(wanted.iter().flat_map(|wanted| check_facts(kind, wanted, got)));
    }
    failures
}

/// Of the pairs that share a name exactly one must be moved.
fn check_moved_groups(groups: &BTreeMap<&str, Vec<&Page>>, pairs: &[Pair]) -> Vec<String> {
    let is_moved = |page: &&&Page| {
        pairs.iter().any(|pair| pair.moved && (pair.before, pair.after) == (page.before, page.after))
    };
    let count = |pages: &[&Page]| pages.iter().filter(is_moved).count();
    let wrong = groups.iter().filter(|(_, pages)| count(pages) != 1);
    wrong
        .map(|(name, pages)| {
            let names: Vec<String> = pages.iter().map(|page| page.name()).collect();
            format!("{name:?}: one of {} should be moved, {} are", names.join(", "), count(pages))
        })
        .collect()
}

/// Every page of both PDFs must be somewhere in the result, whatever the case says.
fn check_complete(outcome: &Outcome, pairs: &[Pair]) -> Vec<String> {
    let missing = |side: &str, count: usize, seen: BTreeSet<usize>| {
        let wanted: BTreeSet<usize> = (1..=count).collect();
        (seen != wanted).then(|| format!("the result has the {side} pages {seen:?}, the PDF has {count}"))
    };
    let before =
        missing("before", outcome.before.pages, pairs.iter().filter_map(|pair| pair.before).collect());
    let after = missing("after", outcome.after.pages, pairs.iter().filter_map(|pair| pair.after).collect());
    before.into_iter().chain(after).collect()
}

/// An added or removed page is new or gone as a whole, so it has no regions, whatever the case says.
fn check_one_sided(pairs: &[Pair]) -> Vec<String> {
    let marked = pairs.iter().filter(|pair| pair.status.is_one_sided() && marks(pair) > 0);
    let text = |pair: &Pair| {
        let name = pair_name(pair.before, pair.after);
        format!("{name}: a page that is {:?} has no regions, this one has {}", pair.status, marks(pair))
    };
    marked.map(text).collect()
}

/// The pages no `[[page]]` names must meet each other in order and be unchanged.
fn check_other_pages(named: &[Page], outcome: &Outcome, pairs: &[Pair]) -> Vec<String> {
    let rest = |count: usize, named: Vec<usize>| (1..=count).filter(move |page| !named.contains(page));
    let before: Vec<usize> =
        rest(outcome.before.pages, named.iter().filter_map(|page| page.before).collect()).collect();
    let after: Vec<usize> =
        rest(outcome.after.pages, named.iter().filter_map(|page| page.after).collect()).collect();
    if before.len() != after.len() {
        return vec![format!(
            "the case leaves {} pages before and {} after unnamed",
            before.len(),
            after.len()
        )];
    }
    let mut wanted: BTreeSet<_> = before.into_iter().zip(after).map(|(a, b)| (Some(a), Some(b))).collect();
    let mut failures = Vec::new();
    let is_named =
        |pair: &&Pair| named.iter().any(|page| (page.before, page.after) == (pair.before, pair.after));
    for pair in pairs.iter().filter(|pair| !is_named(pair)) {
        let name = pair_name(pair.before, pair.after);
        if !wanted.remove(&(pair.before, pair.after)) {
            failures.push(format!("{name}: a pair the case does not expect, {:?}", pair.status));
        } else if pair.status != Status::Unchanged || pair.moved || marks(pair) > 0 {
            failures.push(format!(
                "{name}: should be unchanged, is {:?} with {} boxes",
                pair.status,
                marks(pair)
            ));
        }
    }
    failures
        .extend(wanted.into_iter().map(|(a, b)| format!("{}: the result has no such pair", pair_name(a, b))));
    failures
}

fn marks(pair: &Pair) -> usize {
    pair.regions.before.len() + pair.regions.after.len()
}

fn check_page(loaded: &Loaded, page: &Page, pair: &Pair) -> Vec<String> {
    let mut failures = Vec::new();
    let moved = page.moved.fixed();
    if pair.status != page.status || moved.is_some_and(|moved| moved != pair.moved) {
        let words = |status, moved| format!("{status:?}{}", if moved { " and moved" } else { "" });
        failures.push(format!(
            "should be {}, is {}",
            words(page.status, moved.unwrap_or(false)),
            words(pair.status, pair.moved)
        ));
    }
    if page.follows.is_some() && page.follows != pair.follows {
        failures.push(format!("should follow {:?}, follows {:?}", page.follows, pair.follows));
    }
    let tolerance = &loaded.case.tolerance;
    if let Some(notes) = &page.notes {
        failures.extend(check_notes(notes, &pair.notes, tolerance.by));
    }
    let nothing = Side::default();
    let sides = [
        ("before", page.before, &page.expect.before, &loaded.before.words, &pair.regions.before),
        ("after", page.after, &page.expect.after, &loaded.after.words, &pair.regions.after),
    ];
    for (name, number, side, words, regions) in sides {
        let quiet = page.status == Status::Unchanged;
        let Some((number, side)) = number.zip(side.as_ref().or(quiet.then_some(&nothing))) else { continue };
        let texts = match side.places(words, number) {
            Ok(places) => {
                let (regions, mut texts) = take_spots(&side.spots, regions, tolerance);
                texts.extend(
                    Look { places, rest: side.rest.allowed(), regions, tolerance }.check(side, words, number),
                );
                texts
            }
            Err(error) => vec![error],
        };
        failures.extend(texts.into_iter().map(|text| format!("{name}: {text}")));
    }
    failures
}

/// Finds the one insertion spot in each box and returns the other regions.
fn take_spots(spots: &[Rect], regions: &[Region], tolerance: &Tolerance) -> (Vec<Region>, Vec<String>) {
    let mut left = regions.to_vec();
    let mut failures = Vec::new();
    for spot in spots {
        let around = spot.grown(tolerance.place);
        let is_spot = |region: &Region| {
            let Rect(x0, y0, x1, y1) = region.rect;
            let inside = around.contains((x0, y0)) && around.contains((x1, y1));
            inside && region.level == Level::Changed && x1 - x0 <= SPOT_WIDTH
        };
        let before = left.len();
        left.retain(|region| !is_spot(region));
        if before - left.len() != 1 {
            failures.push(format!("{spot} should hold one insertion spot, holds {}", before - left.len()));
        }
    }
    (left, failures)
}

/// One page as expected and as reported.
struct Look<'a> {
    places: Vec<(Allowed, Place)>,
    rest: Allowed,
    regions: Vec<Region>,
    tolerance: &'a Tolerance,
}

impl Look<'_> {
    fn check(&self, side: &Side, words: &[Word], page: usize) -> Vec<String> {
        let mut failures: Vec<String> =
            self.places.iter().flat_map(|place| self.check_place(place)).collect();
        for word in words.iter().filter(|word| word.page == page && !self.is_named(word.rect)) {
            let allowed = self.governing(center(word.rect));
            failures.extend(self.check_text(&format!("{:?}", word.text), word.rect, allowed));
        }
        failures.extend(self.regions.iter().filter_map(|region| self.check_stray(region)));
        if let Some(most) = side.boxes_at_most.filter(|most| self.regions.len() > *most) {
            failures.push(format!("{} boxes, at most {most} expected", self.regions.len()));
        }
        failures
    }

    fn check_place(&self, (allowed, place): &(Allowed, Place)) -> Vec<String> {
        let is_text = place.name.starts_with('"');
        let check = |rect: &Rect| match is_text {
            true => self.check_text(&place.name, *rect, *allowed),
            false => self.check_box(*rect, *allowed),
        };
        let mut failures: Vec<String> = place.rects.iter().filter_map(check).collect();
        if place.by.is_some() || place.other_page.is_some() {
            failures.extend(place.rects.iter().filter_map(|rect| self.check_shift(place, *rect)));
        }
        failures
    }

    /// The level shown at a point: where boxes overlap, the greatest.
    fn painted(&self, point: (f64, f64)) -> Level {
        let here =
            self.regions.iter().filter(|region| region.rect.grown(self.tolerance.place).contains(point));
        here.map(|region| region.level).max().unwrap_or(Level::Unchanged)
    }

    /// A word must show its level itself.
    fn check_text(&self, name: &str, rect: Rect, allowed: Allowed) -> Option<String> {
        let share = |low, high| rect.share(|point| (low..=high).contains(&self.painted(point)));
        if share(allowed.0, allowed.1) >= self.tolerance.cover {
            return None;
        }
        let levels = [Level::Changed, Level::Shifted, Level::Unchanged];
        let shown = levels.into_iter().max_by(|a, b| share(*a, *a).total_cmp(&share(*b, *b)));
        Some(format!("{name} at {rect} should be {}, is mostly {shown:?}", describe(allowed)))
    }

    /// A drawing is not solid: what is reported inside the box must span it, but need not fill it.
    fn check_box(&self, rect: Rect, allowed: Allowed) -> Option<String> {
        if allowed.0 == Level::Unchanged {
            // Whatever is too bright in here is found by `check_stray` or covers most of the box.
            let too_bright = rect.share(|point| self.painted(point) > allowed.1);
            return (too_bright > 1.0 - self.tolerance.cover)
                .then(|| format!("{rect} should be {}, is brighter", describe(allowed)));
        }
        let fits = |region: &&Region| (allowed.0..=allowed.1).contains(&region.level);
        let marks = self.regions.iter().filter(fits).map(|region| region.rect.grown(self.tolerance.place));
        let mut parts: Vec<Rect> = marks.filter_map(|mark| clip(mark, rect)).collect();
        let hull =
            parts.iter().copied().reduce(|a, b| Rect(a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
        let covered = hull.map_or(0.0, |hull| rect.share(|point| hull.contains(point)));
        if covered < self.tolerance.cover {
            return Some(format!(
                "{rect} should be {}, only {:.0} % of it is",
                describe(allowed),
                covered * 100.0
            ));
        }
        // A smaller area inside has a level of its own and is no gap.
        let inner = self.boxes().filter(|(level, inner)| *level != allowed && size(*inner) < size(rect));
        parts.extend(inner.filter_map(|(_, inner)| clip(inner, rect)));
        let sides = [
            reach((rect.0, rect.2), parts.iter().map(|part| (part.0, part.2)).collect()),
            reach((rect.1, rect.3), parts.iter().map(|part| (part.1, part.3)).collect()),
        ];
        let along = sides[0].marked.max(sides[1].marked);
        let gap = sides[0].gap.max(sides[1].gap);
        (along < self.tolerance.cover || gap > 1.0 - self.tolerance.cover).then(|| {
            format!(
                "{rect} should be {}, has only scattered marks: along {:.0} % of a side, with a gap of {:.0} %",
                describe(allowed),
                along * 100.0,
                gap * 100.0
            )
        })
    }

    /// All marks at the place must tell the expected shift.
    fn check_shift(&self, place: &Place, rect: Rect) -> Option<String> {
        let here = |region: &&Region| {
            let marked = region.rect.grown(self.tolerance.place);
            region.level == Level::Shifted
                && (region.rect.share(|p| rect.contains(p)) >= 0.5
                    || rect.share(|p| marked.contains(p)) >= 0.5)
        };
        let marks: Vec<&Region> = self.regions.iter().filter(here).collect();
        let fits = |region: &&Region| {
            place.by.is_none_or(|by| same_shift(by, region.by, self.tolerance.by))
                && (place.other_page.is_none() || place.other_page == region.other_page)
        };
        if !marks.is_empty() && marks.iter().all(fits) {
            return None;
        }
        let got: Vec<_> = marks.iter().map(|region| (region.by, region.other_page)).collect();
        Some(format!(
            "{} should be shifted by {:?}, other page {:?}, reported: {got:?}",
            place.name, place.by, place.other_page
        ))
    }

    /// A reported box must lie where its level is expected.
    fn check_stray(&self, region: &Region) -> Option<String> {
        let near = |point| {
            self.boxes().any(|(allowed, rect)| {
                allowed.0 >= region.level && rect.grown(self.tolerance.spill).contains(point)
            })
        };
        let stray = region.rect.share(|point| self.governing(point).1 < region.level && !near(point));
        (stray > self.tolerance.stray).then(|| {
            format!(
                "{} is {:?}, {:.0} % of it where that is not expected",
                region.rect,
                region.level,
                stray * 100.0
            )
        })
    }

    /// The smallest named area at a point says what is allowed there, else the rest.
    fn governing(&self, point: (f64, f64)) -> Allowed {
        let here = self.boxes().filter(|(_, rect)| rect.contains(point));
        here.min_by(|a, b| size(a.1).total_cmp(&size(b.1))).map_or(self.rest, |(allowed, _)| allowed)
    }

    fn boxes(&self) -> impl Iterator<Item = (Allowed, Rect)> {
        self.places.iter().flat_map(|(allowed, place)| place.rects.iter().map(|rect| (*allowed, *rect)))
    }

    fn is_named(&self, rect: Rect) -> bool {
        self.boxes().any(|(_, named)| named == rect)
    }
}

fn size(rect: Rect) -> f64 {
    (rect.2 - rect.0) * (rect.3 - rect.1)
}

fn center(rect: Rect) -> (f64, f64) {
    (f64::midpoint(rect.0, rect.2), f64::midpoint(rect.1, rect.3))
}

fn clip(rect: Rect, to: Rect) -> Option<Rect> {
    let part = Rect(rect.0.max(to.0), rect.1.max(to.1), rect.2.min(to.2), rect.3.min(to.3));
    part.is_ordered().then_some(part)
}

fn describe((low, high): Allowed) -> String {
    if low == high { format!("{low:?}") } else { format!("{low:?} to {high:?}") }
}
