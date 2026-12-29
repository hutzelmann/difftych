//! Pages as pixels.

use difftych_model::Picture;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings};
use hayro_interpret::TransformExt;
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::kurbo::Affine;

use crate::content::Contents;
use crate::whole::{self, Known};
use crate::{Unreadable, Warnings, effort};

/// More pixels than this would take gigabytes: an A4 page at 900 dpi fits.
pub const MOST_PIXELS: f32 = 100e6;
/// hayro counts pixels in 16 bits.
pub const LONGEST_SIDE: f32 = 65_535.0;

/// A part of a pixel that is no more than rounding.
const ROUNDING: f32 = 1e-3;

/// Width and height in pixels of a page of this size in pt. A part of a pixel at the edge gets a whole one, as
/// Poppler and MuPDF do it.
pub fn pixels(size: [f32; 2], scale: f32) -> [f32; 2] {
    size.map(|length| (length * scale - ROUNDING).ceil())
}

/// Whether a picture of this width and height in pixels is small enough.
pub fn can_be_drawn([width, height]: [f32; 2]) -> bool {
    width.max(height) <= LONGEST_SIDE && width * height <= MOST_PIXELS
}

pub(crate) fn draw(page: &Page<'_>, scale: f32) -> Result<Picture, Unreadable> {
    let mut problems = whole::check(page, &mut Known::default(), &mut Contents::new(page.xref(), false))?;
    let (width, height) = page.render_dimensions();
    let size = [width, height];
    let is_seen = size.iter().all(|length| length * scale >= 1.0);
    let [width, height] = pixels(size, scale);
    if !is_seen || !can_be_drawn([width, height]) {
        return Err(Unreadable(format!("a picture of {width:.0} x {height:.0} pixels cannot be drawn")));
    }
    if !effort::is_bearable(page) {
        return Err(Unreadable("a picture of it would take too long, the PDF may be broken".into()));
    }
    let warnings = Warnings::default();
    let cache = RenderCache::new();
    // hayro itself would leave out the part of a pixel at the edge.
    let mut context = RenderContext::new(width as u16, height as u16);
    let place = Affine::scale(scale.into()) * page.initial_transform(true).to_kurbo();
    let settings = RenderSettings::default();
    hayro::render_into(page, &cache, &warnings.settings(), &settings, &mut context, place);
    context.flush();
    let mut pixels = Pixmap::new(context.width(), context.height());
    let paper = RasterizerSettings { target_init: TargetInit::Clear(WHITE), ..RasterizerSettings::default() };
    context.render_with(&mut pixels, &mut Resources::default(), paper);
    problems.extend(warnings.problems(page));
    Ok(Picture {
        width: pixels.width().into(),
        height: pixels.height().into(),
        pixels: pixels.data().iter().flat_map(|pixel| [pixel.r, pixel.g, pixel.b]).collect(),
        problems: problems.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::{can_be_drawn, pixels};

    #[test]
    fn a_part_of_a_pixel_gets_a_whole_one_but_rounding_does_not() {
        assert_eq!(pixels([453.543, 255.118], 110.0 / 72.0), [693.0, 390.0]);
        assert_eq!(pixels([360.0, 219.18], 2.0), [720.0, 439.0]);
        // 455.04 pt are just 790 pixels, and an f32 comes to a little more.
        assert_eq!(pixels([455.04, 453.6], 125.0 / 72.0), [790.0, 788.0]);
    }

    #[test]
    fn a_picture_ends_at_its_area_and_at_its_longer_side() {
        assert!(can_be_drawn([10_000.0, 10_000.0]) && can_be_drawn([1.0, 65_535.0]));
        assert!(!can_be_drawn([10_001.0, 10_000.0]));
        assert!(!can_be_drawn([1.0, 65_536.0]) && !can_be_drawn([65_536.0, 1.0]));
    }
}
