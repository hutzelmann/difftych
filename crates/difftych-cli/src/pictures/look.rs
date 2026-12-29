//! Which pairs are drawn, and how.

use std::collections::BTreeSet;

use difftych_core::{Comparison, Note, PagePair, Sides, Status};
use difftych_light::{Mask, Regions};
use serde::Serialize;

use crate::light::{self, Light, by_level};

/// Pages from 1. A side is missing for an added or a removed page.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub before: Option<usize>,
    pub after: Option<usize>,
    /// `None` for a plain picture.
    pub levels: Option<Sides<Regions>>,
    /// `None` for a pair that was not compared.
    pub found: Option<Found>,
}

/// What `compare` says of a pair as a whole.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    status: Status,
    notes: Vec<Note>,
}

impl Found {
    /// A pair that is not listed has no difference.
    fn new(pair: Option<&PagePair>) -> Self {
        let nothing = || Self { status: Status::Unchanged, notes: Vec::new() };
        pair.map_or_else(nothing, |pair| Self { status: pair.status, notes: pair.notes.clone() })
    }
}

impl Drawn {
    pub fn plain(before: usize, after: usize) -> Self {
        Self { before: Some(before), after: Some(after), levels: None, found: None }
    }

    /// The light on each page, or why it is not dimmed. Pages are in pt. Both pages of a pair are
    /// dimmed or neither is.
    pub fn masks(&self, sizes: Sides<[f32; 2]>) -> Sides<Result<Mask, Light>> {
        match &self.levels {
            None => Sides { before: Err(Light::Plain), after: Err(Light::Plain) },
            Some(levels) => light::decide([self.before, self.after], levels, sizes, Mask::new),
        }
    }
}

/// All pairs that have something to show.
pub fn listed(comparison: &Comparison) -> Vec<Drawn> {
    // A page that only stands at another place looks as before.
    let shows = |pair: &&_| {
        let PagePair { status, notes, .. } = pair;
        *status != Status::Unchanged || !notes.is_empty()
    };
    let pairs = comparison.pages.iter().filter(shows);
    pairs
        .map(|pair| Drawn {
            before: pair.before,
            after: pair.after,
            levels: Some(by_level(&pair.regions)),
            found: Some(Found::new(Some(pair))),
        })
        .collect()
}

/// The named pairs, whatever they show. Those with a page that could not be compared are plain.
pub fn named(
    pairs: &[[usize; 2]],
    comparison: &Comparison,
    unreadable: &Sides<BTreeSet<usize>>,
) -> Vec<Drawn> {
    let drawn = |[before, after]: [usize; 2]| {
        if unreadable.before.contains(&before) || unreadable.after.contains(&after) {
            return Drawn::plain(before, after);
        }
        let mut pages = comparison.pages.iter();
        let pair = pages.find(|pair| (pair.before, pair.after) == (Some(before), Some(after)));
        let levels = pair.map_or_else(Sides::default, |pair| by_level(&pair.regions));
        Drawn { levels: Some(levels), found: Some(Found::new(pair)), ..Drawn::plain(before, after) }
    };
    pairs.iter().copied().map(drawn).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use difftych_core::{Comparison, Level, PagePair, Region, Sides, Status};
    use difftych_light::Regions;
    use difftych_model::Rect;

    use super::{Drawn, Light, listed, named};

    const AREA: Rect = Rect::new(1.0, 2.0, 3.0, 4.0);

    fn pair(before: usize, after: usize, status: Status, moved: bool) -> PagePair {
        let region = Region { area: AREA, level: Level::Changed, by: None, other_page: None };
        let after_side = if status == Status::Changed { vec![region] } else { Vec::new() };
        PagePair {
            before: Some(before),
            after: Some(after),
            status,
            moved,
            follows: None,
            size: Sides::default(),
            notes: Vec::new(),
            regions: Sides { before: Vec::new(), after: after_side },
        }
    }

    fn comparison() -> Comparison {
        let pages = vec![pair(1, 1, Status::Changed, false), pair(5, 2, Status::Unchanged, true)];
        Comparison { pages, ..Comparison::default() }
    }

    #[test]
    fn a_page_that_only_moved_in_the_document_is_not_drawn() {
        let drawn = listed(&comparison());
        assert_eq!(drawn.len(), 1);
        assert_eq!(drawn[0].levels.as_ref().unwrap().after.changed, [AREA]);
    }

    #[test]
    fn a_named_pair_is_drawn_also_without_a_change() {
        let drawn = named(&[[5, 2], [7, 7]], &comparison(), &Sides::default());
        assert!(drawn.iter().all(|pair| pair.levels == Some(Sides::default())));
        assert_eq!(drawn.len(), 2);
    }

    #[test]
    fn a_page_without_a_partner_or_a_mark_says_why_it_is_not_dimmed() {
        let marks = |before, after, levels| {
            let masks = Drawn { before, after, levels, found: None }.masks(Sides::default());
            assert_eq!(masks.before.as_ref().err(), masks.after.as_ref().err());
            masks.before.map(|_| ())
        };
        let none = || Some(Sides::default());
        assert_eq!(marks(None, Some(1), none()), Err(Light::Added));
        assert_eq!(marks(Some(1), None, none()), Err(Light::Removed));
        assert_eq!(marks(Some(1), Some(1), none()), Err(Light::NoMark));
        assert_eq!(marks(None, Some(1), None), Err(Light::Plain));
        assert!(
            listed(&comparison())[0].masks(Sides { before: [200.0; 2], after: [200.0; 2] }).after.is_ok()
        );
    }

    #[test]
    fn a_page_that_is_mostly_lit_keeps_its_partner_from_being_dimmed() {
        const PAGE: [f32; 2] = [200.0, 160.0];
        let (some, most) = (AREA, Rect::new(30.0, 30.0, 170.0, 130.0));
        let lights = |before: &[Rect], after: &[Rect]| {
            let side = |changed: &[Rect]| Regions { changed: changed.to_vec(), shifted: Vec::new() };
            let levels = Some(Sides { before: side(before), after: side(after) });
            let masks = Drawn { levels, ..Drawn::plain(1, 1) }.masks(Sides { before: PAGE, after: PAGE });
            [masks.before, masks.after].map(|mask| mask.err())
        };
        let (full, other) = (Some(Light::MostlyLit), Some(Light::OtherMostlyLit));
        assert_eq!(lights(&[some], &[some]), [None, None]);
        assert_eq!(lights(&[some], &[]), [None, None]);
        assert_eq!(lights(&[some], &[most]), [other, full]);
        assert_eq!(lights(&[most], &[]), [full, other]);
        assert_eq!(lights(&[most], &[most]), [full, full]);
    }

    #[test]
    fn a_pair_that_cannot_be_compared_is_drawn_plain() {
        let unreadable = Sides { before: BTreeSet::from([1]), after: BTreeSet::new() };
        let drawn = named(&[[1, 1], [5, 2]], &comparison(), &unreadable);
        assert_eq!(drawn[0], Drawn::plain(1, 1));
        assert!(drawn[1].levels.is_some());
    }
}
