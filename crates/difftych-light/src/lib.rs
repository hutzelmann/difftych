//! Shows the levels of a page as brightness: what changed looks as it is, what only shifted is half
//! lit, the rest is dim. The spec is `pictures`.
//!
//! Takes only pixels and regions. It knows neither PDFs nor how the regions were found.

mod axis;
mod grid;
mod mask;

use difftych_model::Rect;

pub use mask::{Mask, is_mostly_lit};

/// How bright the rest of a light page stays.
const REST: f32 = 0.55;
/// A pixel below this mean of red, green and blue is dark. Here fading to grey starts to show more
/// than dimming does.
const DARK: u32 = 70;
/// What the rest of a dark page fades to.
const GREY: f32 = 128.0;

/// The parts of one page that have a level, in pt from its top left corner.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Regions {
    pub changed: Vec<Rect>,
    pub shifted: Vec<Rect>,
}

/// Pixels to change in place: red, green, blue, row by row from the top.
pub struct Pixels<'a> {
    pub width: usize,
    pub data: &'a mut [u8],
}

/// Whether more than half of the pixels are dark.
pub fn is_dark(pixels: &[u8]) -> bool {
    let (all, _) = pixels.as_chunks::<3>();
    let dark = all.iter().filter(|pixel| pixel.iter().map(|part| u32::from(*part)).sum::<u32>() < 3 * DARK);
    2 * dark.count() > all.len()
}

/// Dims what the mask leaves out, `scale` pixels for each pt. Fully lit pixels stay as they are.
pub fn shine(pixels: &mut Pixels<'_>, mask: &Mask, scale: f32) {
    let dark = is_dark(pixels.data);
    let columns = mask.columns(pixels.width, scale);
    for (y, row) in pixels.data.chunks_exact_mut(pixels.width.max(1) * 3).enumerate() {
        let line = mask.line(y, scale);
        let (row, _) = row.as_chunks_mut::<3>();
        for (pixel, column) in row.iter_mut().zip(&columns) {
            let light = line.at(*column);
            if light < 1.0 {
                *pixel = if dark { faded(*pixel, light) } else { dimmed(*pixel, light) };
            }
        }
    }
}

fn dimmed(pixel: [u8; 3], light: f32) -> [u8; 3] {
    let share = REST + (1.0 - REST) * light;
    pixel.map(|part| (f32::from(part) * share).round() as u8)
}

fn faded(pixel: [u8; 3], light: f32) -> [u8; 3] {
    let mean = pixel.iter().map(|part| f32::from(*part)).sum::<f32>() / 3.0;
    let grey = (1.0 - REST) * mean + REST * GREY;
    pixel.map(|part| (grey + (f32::from(part) - grey) * light).round() as u8)
}
