//! What an image looks like from afar.

/// An image in few cells, from the top left, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coarse {
    /// Cells across and down, each at least 1.
    size: [usize; 2],
    /// Brightness and opacity.
    cells: Vec<[u8; 2]>,
}

/// Cells on each side at most.
const MOST: usize = 64;

impl Coarse {
    /// `pixel` gives the brightness and opacity of each of the pixels; there must be some.
    pub fn new(size: [usize; 2], pixel: impl Fn(usize) -> [u8; 2]) -> Self {
        let cells = size.map(|side| side.clamp(1, MOST));
        let start = |axis: usize, cell: usize| cell * size[axis] / cells[axis];
        let mean = |x: usize, y: usize| {
            let (mut sum, mut count) = ([0u64; 2], 0);
            for row in start(1, y)..start(1, y + 1) {
                for column in start(0, x)..start(0, x + 1) {
                    let pixel = pixel(row * size[0] + column);
                    sum = [sum[0] + u64::from(pixel[0]), sum[1] + u64::from(pixel[1])];
                    count += 1;
                }
            }
            sum.map(|sum| (sum / count.max(1)) as u8)
        };
        let row = |y: usize| (0..cells[0]).map(move |x| (x, y));
        Self { size: cells, cells: (0..cells[1]).flat_map(row).map(|(x, y)| mean(x, y)).collect() }
    }

    /// Brightness and opacity at a place from (0, 0), the top left corner, to (1, 1).
    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        // The value of a cell holds for its middle; between them it changes evenly.
        let place = |at: f32, cells: usize| {
            let at = (at * cells as f32 - 0.5).clamp(0.0, (cells - 1) as f32);
            let first = at.floor() as usize;
            (first, (first + 1).min(cells - 1), at - at.floor())
        };
        let (left, right, across) = place(x, self.size[0]);
        let (top, bottom, down) = place(y, self.size[1]);
        [0, 1].map(|part| {
            let cell = |x: usize, y: usize| f32::from(self.cells[y * self.size[0] + x][part]);
            let row = |y: usize| cell(left, y) * (1.0 - across) + cell(right, y) * across;
            row(top) * (1.0 - down) + row(bottom) * down
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Coarse;

    #[test]
    fn a_coarse_image_changes_evenly_between_its_cells() {
        for size in [[500, 3], [585, 488]] {
            let image = Coarse::new(size, |pixel| [(255 * (pixel % size[0]) / (size[0] - 1)) as u8, 255]);
            for (x, light) in [(0.25, 63.75), (0.5, 127.5), (0.9, 229.5)] {
                assert!((image.at(x, 0.5)[0] - light).abs() < 2.0, "{size:?} at {x}: {:?}", image.at(x, 0.5));
            }
            assert!((image.at(0.5, 0.5)[1] - 255.0).abs() < 0.01);
        }
        let one = Coarse::new([1, 1], |_| [7, 9]);
        assert_eq!((one.at(0.0, 0.0), one.at(1.0, 1.0)), ([7.0, 9.0], [7.0, 9.0]));
    }
}
