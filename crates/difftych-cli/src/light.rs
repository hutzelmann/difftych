//! Whether the pages of a pair are dimmed, and if not, why. Both commands ask here, so they say the same.

use difftych_core::{Level, PagePair, Region, Sides};
use difftych_light::{Regions, is_mostly_lit};
use serde::Serialize;

/// Whether a page is dimmed, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Light {
    Dimmed,
    Added,
    Removed,
    /// Neither page of the pair has a region, so there is nothing to point at.
    NoMark,
    /// Changes light most of this page.
    MostlyLit,
    /// Changes light most of its partner. A dim page beside one that is not would seem to say more.
    OtherMostlyLit,
    /// The picture is without the levels.
    Plain,
}

/// A side is missing for an added or a removed page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Lights {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Light>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Light>,
}

impl Lights {
    /// For a pair as `pictures` would draw it. The regions tell it, so nothing is drawn.
    pub fn of(pair: &PagePair) -> Self {
        let sizes = Sides {
            before: pair.size.before.unwrap_or_default(),
            after: pair.size.after.unwrap_or_default(),
        };
        let some_dark = |regions: &Regions, size| (!is_mostly_lit(regions, size)).then_some(());
        let sides = decide([pair.before, pair.after], &by_level(&pair.regions), sizes, some_dark);
        let light = |side: Result<(), Light>| side.err().unwrap_or(Light::Dimmed);
        Self {
            before: pair.before.map(|_| light(sides.before)),
            after: pair.after.map(|_| light(sides.after)),
        }
    }
}

/// What `dim` makes of each page, or why it is not dimmed. Both pages of a pair are dimmed or neither is.
/// `dim` gives `None` for a page that changes light for the most part. Sizes are in pt.
pub fn decide<T>(
    pages: [Option<usize>; 2],
    regions: &Sides<Regions>,
    sizes: Sides<[f32; 2]>,
    dim: impl Fn(&Regions, [f32; 2]) -> Option<T>,
) -> Sides<Result<T, Light>> {
    let neither = |reason| Sides { before: Err(reason), after: Err(reason) };
    if pages[0].is_none() {
        return neither(Light::Added);
    }
    if pages[1].is_none() {
        return neither(Light::Removed);
    }
    if *regions == Sides::default() {
        return neither(Light::NoMark);
    }
    match (dim(&regions.before, sizes.before), dim(&regions.after, sizes.after)) {
        (Some(before), Some(after)) => Sides { before: Ok(before), after: Ok(after) },
        (before, after) => {
            let reason =
                |side: Option<T>| Err(if side.is_some() { Light::OtherMostlyLit } else { Light::MostlyLit });
            Sides { before: reason(before), after: reason(after) }
        }
    }
}

/// The areas of each level.
pub fn by_level(regions: &Sides<Vec<Region>>) -> Sides<Regions> {
    let of = |regions: &[Region], level| {
        regions.iter().filter(|region| region.level == level).map(|region| region.area).collect()
    };
    let side = |regions: &[Region]| Regions {
        changed: of(regions, Level::Changed),
        shifted: of(regions, Level::Shifted),
    };
    Sides { before: side(&regions.before), after: side(&regions.after) }
}
