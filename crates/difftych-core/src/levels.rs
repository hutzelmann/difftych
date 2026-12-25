//! The levels of what stands on one pair of pages.
//!
//! A first answer: when anything differs, all of the page is changed.

use difftych_model::Page;

use crate::Level;
use crate::compare::Settings;
use crate::look;
use crate::result::{Region, Sides};

/// What changed or shifted between two versions of a page. Nothing when they look the same.
pub fn regions(before: &Page, after: &Page, _settings: &Settings) -> Sides<Vec<Region>> {
    if look::same(&before.drawing, &after.drawing) {
        return Sides::default();
    }
    let all = |page: &Page| {
        let ink = look::seen(&page.drawing).map(|seen| seen.area).reduce(|all, area| all.union(&area));
        ink.map(|area| Region { area, level: Level::Changed, by: None, other_page: None })
            .into_iter()
            .collect()
    };
    Sides { before: all(before), after: all(after) }
}
