//! How much light falls on each place of a page.

use crate::Regions;
use crate::grid::{Grid, MARGIN};

/// One level: how far its light reaches around the content, and the standard deviation of the blur
/// that makes the edge soft, both in pt.
struct Light {
    reach: f32,
    blur: f32,
}

const CHANGED: Light = Light { reach: 24.0, blur: 6.0 };
const SHIFTED: Light = Light { reach: 8.0, blur: 3.0 };
/// How much of the full light falls on what only shifted.
const HALF: f32 = 0.5;
/// The blur leaves the inside a little below 1. From here on it counts as full, so that what
/// changed keeps its colours exactly.
const FULL: f32 = 0.98;
/// A page with more than this share in the light of changes is not dimmed: the few places left
/// would look like holes.
const MOST: f32 = 0.6;

/// The light on a page, from 0 to 1. It is worked out in steps of one pt, so it is the same for
/// each size of the picture.
pub struct Mask(Grid);

/// A place between two rows or two columns of cells: the first one, and how far it is to the next.
#[derive(Clone, Copy)]
pub(crate) struct Between {
    first: usize,
    rest: f32,
}

/// The light along one row of pixels.
pub(crate) struct Line<'a> {
    above: &'a [f32],
    below: &'a [f32],
    rest: f32,
}

impl Mask {
    /// For a page of `size` in pt. `None` when changes light most of the page: then it is shown
    /// as it is.
    pub fn new(regions: &Regions, size: [f32; 2]) -> Option<Self> {
        let mut changed = Grid::new(size);
        if !regions.changed.is_empty() {
            for area in &regions.changed {
                changed.add(area, CHANGED.reach);
            }
            changed.fill_islands();
            if changed.share() > MOST {
                return None;
            }
            changed.blur(CHANGED.blur);
        }
        let mut shifted = Grid::new(size);
        if !regions.shifted.is_empty() {
            for area in &regions.shifted {
                shifted.add(area, SHIFTED.reach);
            }
            shifted.blur(SHIFTED.blur);
        }
        let full = |cell: f32| (cell / FULL).min(1.0);
        for (cell, other) in changed.cells.iter_mut().zip(&shifted.cells) {
            *cell = full(*cell).max(HALF * full(*other));
        }
        Some(Self(changed))
    }

    pub(crate) fn columns(&self, count: usize, scale: f32) -> Vec<Between> {
        (0..count).map(|x| between(x, scale, self.0.width)).collect()
    }

    pub(crate) fn line(&self, y: usize, scale: f32) -> Line<'_> {
        let Between { first, rest } = between(y, scale, self.0.height);
        let row = |y: usize| &self.0.cells[y * self.0.width..(y + 1) * self.0.width];
        Line { above: row(first), below: row(first + 1), rest }
    }
}

impl Line<'_> {
    pub(crate) fn at(&self, Between { first, rest }: Between) -> f32 {
        let along = |row: &[f32]| row[first] + (row[first + 1] - row[first]) * rest;
        let (above, below) = (along(self.above), along(self.below));
        above + (below - above) * self.rest
    }
}

/// Where the middle of a pixel lies between the middles of the cells.
fn between(pixel: usize, scale: f32, cells: usize) -> Between {
    let place = (pixel as f32 + 0.5) / scale + MARGIN as f32 - 0.5;
    let first = (place as usize).min(cells - 2);
    Between { first, rest: (place - first as f32).clamp(0.0, 1.0) }
}
