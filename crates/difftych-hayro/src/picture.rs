//! Pages as pixels.

use difftych_model::Picture;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use hayro_interpret::hayro_syntax::page::Page;

use crate::content::Contents;
use crate::whole::{self, Known};
use crate::{Unreadable, Warnings, effort};

/// More pixels than this would take gigabytes: an A4 page at 900 dpi fits.
const MOST_PIXELS: f32 = 100e6;
/// hayro counts pixels in 16 bits.
const LONGEST_SIDE: f32 = 65_535.0;

pub(crate) fn draw(page: &Page<'_>, scale: f32) -> Result<Picture, Unreadable> {
    let mut problems = whole::check(page, &mut Known::default(), &mut Contents::new(page.xref(), false))?;
    let (width, height) = page.render_dimensions();
    let (width, height) = (width * scale, height * scale);
    let fits = width >= 1.0
        && height >= 1.0
        && width <= LONGEST_SIDE
        && height <= LONGEST_SIDE
        && width * height <= MOST_PIXELS;
    if !fits {
        return Err(Unreadable(format!("a picture of {width:.0} x {height:.0} pixels cannot be drawn")));
    }
    if !effort::is_bearable(page) {
        return Err(Unreadable("a picture of it would take too long, the PDF may be broken".into()));
    }
    let warnings = Warnings::default();
    let size = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
    let cache = RenderCache::new();
    let pixels = hayro::render(page, &cache, &warnings.settings(), &RenderSettings::default(), &size);
    problems.extend(warnings.problems());
    Ok(Picture {
        width: pixels.width().into(),
        height: pixels.height().into(),
        pixels: pixels.data().iter().flat_map(|pixel| [pixel.r, pixel.g, pixel.b]).collect(),
        problems: problems.into_iter().collect(),
    })
}
