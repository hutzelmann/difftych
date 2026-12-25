//! A page as cells of one pt, with a margin around it.

use difftych_model::Rect;

/// Cells beyond each edge of the page, so that the light does not end there. As wide as the widest
/// blur reaches.
pub(crate) const MARGIN: usize = 18;

/// A value from 0 to 1 for each cell.
pub(crate) struct Grid {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) cells: Vec<f32>,
}

impl Grid {
    /// An empty one for a page of this size in pt.
    pub(crate) fn new(size: [f32; 2]) -> Self {
        let [width, height] = size.map(|length| length.max(0.0).ceil() as usize + 2 * MARGIN);
        Self { width, height, cells: vec![0.0; width * height] }
    }

    /// Fills all cells whose middle is at most `reach` away from the box; those at the edge partly.
    pub(crate) fn add(&mut self, area: &Rect, reach: f32) {
        let around = area.grown(reach + 1.0);
        let cell = |place: f32, count: usize| ((place + MARGIN as f32).max(0.0) as usize).min(count);
        let middle = |cell: usize| cell as f32 - MARGIN as f32 + 0.5;
        let outside = |place: f32, from: f32, to: f32| (from - place).max(place - to).max(0.0);
        let columns = cell(around.left, self.width)..cell(around.right + 1.0, self.width);
        for y in cell(around.top, self.height)..cell(around.bottom + 1.0, self.height) {
            let down = outside(middle(y), area.top, area.bottom);
            for x in columns.clone() {
                let across = outside(middle(x), area.left, area.right);
                let distance = (across * across + down * down).sqrt();
                let share = (reach - distance + 0.5).clamp(0.0, 1.0);
                let held = &mut self.cells[y * self.width + x];
                *held = held.max(share);
            }
        }
    }

    /// Fills what cannot be reached from the edge without crossing a filled cell.
    pub(crate) fn fill_islands(&mut self) {
        let (width, height) = (self.width, self.height);
        let mut reached = vec![false; self.cells.len()];
        let edge = (0..width)
            .flat_map(|x| [x, (height - 1) * width + x])
            .chain((0..height).flat_map(|y| [y * width, y * width + width - 1]));
        let mut open: Vec<usize> = edge.collect();
        while let Some(cell) = open.pop() {
            if reached[cell] || self.cells[cell] >= 0.5 {
                continue;
            }
            reached[cell] = true;
            let (x, y) = (cell % width, cell / width);
            open.extend((x > 0).then(|| cell - 1));
            open.extend((x + 1 < width).then(|| cell + 1));
            open.extend((y > 0).then(|| cell - width));
            open.extend((y + 1 < height).then(|| cell + width));
        }
        let islands: Vec<usize> =
            (0..self.cells.len()).filter(|cell| !reached[*cell] && self.cells[*cell] < 0.5).collect();
        for cell in islands {
            // Its rim too, which the shape around it fills only partly. An island never touches the
            // edge of the grid, so there are cells on all sides.
            for row in [cell - width, cell, cell + width] {
                self.cells[row - 1..=row + 1].fill(1.0);
            }
        }
    }

    /// The share of the page itself, without the margin, that is at least half filled.
    pub(crate) fn share(&self) -> f32 {
        let rows = self.cells.chunks_exact(self.width).skip(MARGIN).take(self.height - 2 * MARGIN);
        let columns = MARGIN..self.width - MARGIN;
        let filled = rows.flat_map(|row| &row[columns.clone()]).filter(|cell| **cell >= 0.5).count();
        filled as f32 / ((self.height - 2 * MARGIN) * columns.len()).max(1) as f32
    }

    /// Blurs with a Gaussian of this standard deviation in pt.
    pub(crate) fn blur(&mut self, deviation: f32) {
        let reach = (3.0 * deviation).round() as usize;
        let weight = |away: usize| (-0.5 * (away as f32 / deviation).powi(2)).exp();
        let all = weight(0) + 2.0 * (1..=reach).map(weight).sum::<f32>();
        let weights: Vec<f32> = (0..=reach).map(|away| weight(away) / all).collect();
        let width = self.width;
        for row in self.cells.chunks_exact_mut(width) {
            // Most rows of most pages are empty.
            if row.iter().any(|cell| *cell > 0.0) {
                let old = row.to_vec();
                for (x, cell) in row.iter_mut().enumerate() {
                    let both = |away: usize| old[x.saturating_sub(away)] + old[(x + away).min(width - 1)];
                    let sides = weights[1..].iter().zip(1..).map(|(weight, away)| weight * both(away));
                    *cell = weights[0] * old[x] + sides.sum::<f32>();
                }
            }
        }
        let old = std::mem::take(&mut self.cells);
        let row = |y: usize| &old[y * width..(y + 1) * width];
        self.cells = vec![0.0; old.len()];
        for (y, cells) in self.cells.chunks_exact_mut(width).enumerate() {
            let mut add = |from: &[f32], weight: f32| {
                for (cell, value) in cells.iter_mut().zip(from) {
                    *cell += weight * value;
                }
            };
            add(row(y), weights[0]);
            for (weight, away) in weights[1..].iter().zip(1..) {
                add(row(y.saturating_sub(away)), *weight);
                add(row((y + away).min(self.height - 1)), *weight);
            }
        }
    }
}
