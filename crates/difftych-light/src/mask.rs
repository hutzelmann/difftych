//! How much light falls on each place of a page.

use difftych_model::Rect;

use crate::Regions;
use crate::axis::Between;
use crate::grid::Grid;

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

/// The light along one row of pixels.
pub(crate) struct Line<'a> {
    above: &'a [f32],
    below: &'a [f32],
    rest: f32,
}

/// Whether changes light most of a page of `size` in pt, so that there is no `Mask` for it. This takes
/// less than the mask.
pub fn is_mostly_lit(regions: &Regions, size: [f32; 2]) -> bool {
    let changed = &regions.changed;
    may_fill_most(changed, size) && fills_most(&mut Grid::new(size, changed.iter(), CHANGED.reach), changed)
}

/// Whether the box around all light, islands included, covers most of the page. On most pages it does not,
/// and then the grid is not needed.
fn may_fill_most(changed: &[Rect], size: [f32; 2]) -> bool {
    let Some(all) = changed.iter().copied().reduce(|all, area| all.union(&area)) else { return false };
    // Cells count as a whole, so the box is a little larger than the reach.
    let around = all.grown(CHANGED.reach + 2.0);
    let [width, height] = size.map(|length| length.max(0.0).ceil());
    let across = around.right.min(width) - around.left.max(0.0);
    let down = around.bottom.min(height) - around.top.max(0.0);
    // Also true for lengths that are no numbers: then the grid tells.
    let little = across.max(0.0) * down.max(0.0) <= MOST * width * height;
    !little
}

/// Fills an empty grid with the light around what changed, without its soft edge, and tells whether it
/// covers most of the page.
fn fills_most(grid: &mut Grid, changed: &[Rect]) -> bool {
    for area in changed {
        grid.add(area, CHANGED.reach);
    }
    grid.fill_islands();
    grid.share() > MOST
}

impl Mask {
    /// For a page of `size` in pt. `None` when changes light most of the page: then it is shown
    /// as it is, and so must be the other page of its pair.
    pub fn new(regions: &Regions, size: [f32; 2]) -> Option<Self> {
        let areas = regions.changed.iter().chain(&regions.shifted);
        Self::on(Grid::new(size, areas, CHANGED.reach), regions)
    }

    /// On an empty grid that was made for these regions.
    fn on(mut changed: Grid, regions: &Regions) -> Option<Self> {
        if !regions.changed.is_empty() {
            if fills_most(&mut changed, &regions.changed) {
                return None;
            }
            changed.blur(CHANGED.blur);
        }
        let mut shifted = changed.empty();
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
        (0..count).map(|x| self.0.across.between(x, scale)).collect()
    }

    pub(crate) fn line(&self, y: usize, scale: f32) -> Line<'_> {
        let Between { first, second, rest } = self.0.down.between(y, scale);
        let width = self.0.across.len();
        let row = |y: usize| &self.0.cells[y * width..(y + 1) * width];
        Line { above: row(first), below: row(second), rest }
    }
}

impl Line<'_> {
    pub(crate) fn at(&self, Between { first, second, rest }: Between) -> f32 {
        let along = |row: &[f32]| row[first] + (row[second] - row[first]) * rest;
        let (above, below) = (along(self.above), along(self.below));
        above + (below - above) * self.rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The light when no two rows and no two columns are held as one.
    fn in_full(regions: &Regions, size: [f32; 2]) -> Option<Mask> {
        let corner = Rect::new(0.0, 0.0, 1.0, 1.0);
        let grid = Grid::new(size, [&corner].into_iter(), size[0] + size[1]);
        assert!(grid.cells.len() as f32 > size[0] * size[1]);
        Mask::on(grid, regions)
    }

    #[test]
    fn rows_and_columns_held_once_change_nothing() {
        let size = [400.5, 500.0];
        let word = Rect::new(200.3, 240.7, 230.0, 250.2);
        // A frame whose middle is an island, from its upper left to its lower right corner.
        let frame = |[left, top]: [f32; 2], [right, bottom]: [f32; 2]| {
            vec![
                Rect::new(left, top, right, top + 1.0),
                Rect::new(left, bottom - 1.0, right, bottom),
                Rect::new(left, top, left + 1.0, bottom),
                Rect::new(right - 1.0, top, right, bottom),
            ]
        };
        let corners = vec![Rect::new(0.0, 0.0, 9.0, 9.0), Rect::new(390.0, 490.0, 400.0, 499.0)];
        let cases = [
            (corners, vec![word]),
            (frame([50.2, 40.0], [280.0, 290.9]), vec![Rect::new(20.0, 400.0, 380.0, 480.0)]),
            // Lit up to just below and just above 60 % of the page.
            (vec![Rect::new(0.0, 0.0, 401.0, 275.0)], vec![word]),
            (vec![Rect::new(0.0, 0.0, 401.0, 278.0)], vec![word]),
            (vec![Rect::EVERYWHERE], vec![]),
            (vec![], frame([-50.0, 30.0], [250.0, 2000.0])),
        ];
        let mut dimmed = Vec::new();
        for (changed, shifted) in cases {
            let regions = Regions { changed, shifted };
            let (mask, full) = (Mask::new(&regions, size), in_full(&regions, size));
            dimmed.push(mask.is_some());
            assert_eq!(mask.is_some(), full.is_some(), "{regions:?}");
            assert_eq!(mask.is_none(), is_mostly_lit(&regions, size), "{regions:?}");
            let (Some(mask), Some(full)) = (mask, full) else { continue };
            assert!(mask.0.cells.len() < full.0.cells.len());
            // Each pixel lies between cells, and each cell of the page counts for some pixel.
            let columns = [mask.columns(360, 0.9), full.columns(360, 0.9)];
            for y in 0..450 {
                let (line, other) = (mask.line(y, 0.9), full.line(y, 0.9));
                for (x, (column, its)) in columns[0].iter().zip(&columns[1]).enumerate() {
                    assert_eq!(line.at(*column), other.at(*its), "pixel {x}, {y} of {regions:?}");
                }
            }
        }
        assert_eq!(dimmed, [true, true, true, false, false, true]);
    }

    /// Boxes that grow from a corner and from the middle, past the share at which a page is no longer dimmed.
    #[test]
    fn the_box_around_the_light_never_hides_a_page_that_is_mostly_lit() {
        let size = [200.0, 160.5];
        let mut lit = [0; 2];
        for step in 0..160 {
            let long = step as f32 + 0.3;
            let middle =
                Rect::new(100.0 - long / 2.0, 80.0 - long / 2.0, 100.0 + long / 2.0, 80.0 + long / 2.0);
            let ends = vec![Rect::new(0.0, 0.0, long, 9.0), Rect::new(0.0, 150.0, long, 160.0)];
            for changed in [vec![Rect::new(0.0, 0.0, long, long)], vec![middle], ends] {
                let regions = Regions { changed, shifted: vec![] };
                let is_lit = is_mostly_lit(&regions, size);
                assert_eq!(is_lit, Mask::new(&regions, size).is_none(), "{regions:?}");
                lit[usize::from(is_lit)] += 1;
            }
        }
        assert!(lit.iter().all(|count| *count > 50), "{lit:?}");
    }

    #[test]
    fn a_huge_page_with_two_small_changes_takes_little_memory() {
        let changed =
            vec![Rect::new(100.0, 100.0, 140.0, 112.0), Rect::new(14_300.0, 14_300.0, 14_340.0, 14_312.0)];
        let mask = Mask::new(&Regions { changed, shifted: vec![] }, [14_400.0; 2]).unwrap();
        assert!(mask.0.cells.len() < 100_000, "{} cells", mask.0.cells.len());
    }
}
