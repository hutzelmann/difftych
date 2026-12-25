//! Tells before a picture is drawn whether it can be done in sensible time.
//!
//! hayro draws a glyph of a Type 3 font, a pattern or a form anew each time it is used. In a broken
//! PDF where these hold each other that may never end, and hayro cannot be stopped once it draws.
//! So this adds up what it would do, looking at each glyph, pattern and mask only once.

use std::collections::{HashMap, HashSet};
use std::panic::{self, AssertUnwindSafe};

use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::kurbo::{Affine, BezPath, Rect};
use hayro_interpret::pattern::{Pattern, TilingPattern};
use hayro_interpret::{
    BlendMode, CacheKey, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, Paint, SoftMask, interpret_page,
};

use crate::outlines::UNITS;

/// The most a page may take beside what stands in its own content. A path, a glyph or an image
/// counts 1, which is some microseconds. The largest of 8,800 real pages came to 17,000.
const MOST: f64 = 1e6;
/// Every form brings a clip, and hayro takes longer for it than for a path.
const CLIP: f64 = 5.0;
/// Patterns and masks are drawn as pictures of their own. So many of their pixels, at one for each
/// pt, count 1.
const PIXELS: f64 = 400.0;

/// Leaves hayro from within when it is too much.
struct TooMuch;

/// Whether drawing the page ends in sensible time. This does not depend on the size of the picture,
/// nor on how fast the computer is.
pub(crate) fn is_bearable(page: &Page<'_>) -> bool {
    let (width, height) = page.render_dimensions();
    let frame = Rect::new(0.0, 0.0, width.into(), height.into());
    let transform = Affine::new(page.initial_transform(true).as_coeffs());
    let cache = InterpreterCache::new();
    let mut context = Context::new(transform, frame, &cache, page.xref(), InterpreterSettings::default());
    // A page may draw as much as it likes by itself: each thing takes at least a byte.
    let own = page.page_stream().unwrap_or_default().len() as f64;
    let mut counter = Counter {
        spent: 0.0,
        most: MOST + own,
        paper: frame,
        depth: 0,
        masks: HashSet::new(),
        known: &mut HashMap::new(),
    };
    let work = AssertUnwindSafe(|| interpret_page(page, &mut context, &mut counter));
    match panic::catch_unwind(work) {
        Ok(()) => true,
        Err(cause) if cause.is::<TooMuch>() => false,
        Err(cause) => panic::resume_unwind(cause),
    }
}

/// What is drawn, the paint it is given from outside, and the depth.
type Key = (u128, u128, usize);

struct Counter<'c> {
    spent: f64,
    most: f64,
    paper: Rect,
    /// How many glyphs, patterns and masks this is in. hayro draws nothing below a certain depth, so
    /// what one takes depends on it.
    depth: usize,
    /// hayro keeps the masks of one picture.
    masks: HashSet<u128>,
    known: &'c mut HashMap<Key, f64>,
}

impl Counter<'_> {
    fn spend(&mut self, effort: f64) {
        self.spent += effort;
        if self.spent > self.most {
            // Not a panic: nothing is reported.
            panic::resume_unwind(Box::new(TooMuch));
        }
    }

    /// What it takes to draw something once.
    fn once(&mut self, thing: u128, paint: u128, draw: impl FnOnce(&mut Counter<'_>)) -> f64 {
        let key = (thing, paint, self.depth);
        if let Some(known) = self.known.get(&key) {
            return *known;
        }
        let mut inner = Counter {
            spent: 0.0,
            depth: self.depth + 1,
            masks: HashSet::new(),
            known: &mut *self.known,
            ..*self
        };
        draw(&mut inner);
        let effort = inner.spent;
        self.known.insert(key, effort);
        effort
    }

    /// `area` is where the paint is needed, on the page.
    fn paint(&mut self, paint: &Paint<'_>, area: impl FnOnce() -> f64) {
        if let Paint::Pattern(pattern) = paint
            && let Pattern::Tiling(tiling) = &**pattern
        {
            let cell = self.once(tiling.cache_key(), 0, |inner| {
                tiling.interpret(inner, tiling.matrix);
            });
            let step = f64::from(tiling.x_step) * f64::from(tiling.y_step) * tiling.matrix.determinant();
            self.spend(cell * copies(tiling) + step.abs().min(area()).min(self.paper.area()) / PIXELS);
        }
    }

    fn mask(&mut self, mask: Option<&SoftMask<'_>>) {
        if let Some(mask) = mask
            && self.masks.insert(mask.cache_key())
        {
            let effort = self.once(mask.cache_key(), 0, |inner| mask.interpret(inner));
            self.spend(effort + self.paper.area() / PIXELS);
        }
    }
}

/// How often hayro draws a cell to make a tile: more than once when it is larger than its step.
fn copies(tiling: &TilingPattern<'_>) -> f64 {
    let along = |size: f64, step: f32| (size / f64::from(step.abs())).ceil().max(1.0);
    along(tiling.bbox.width(), tiling.x_step) * along(tiling.bbox.height(), tiling.y_step)
}

impl<'a> Device<'a> for Counter<'_> {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, _: &DrawMode) {
        self.spend(1.0);
        let paper = self.paper;
        let area = || props.transform.transform_rect_bbox(path.control_box()).intersect(paper).area();
        self.paint(&props.paint, area);
        self.mask(props.soft_mask.as_ref());
    }

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        let times = match mode {
            DrawMode::Invisible => return,
            DrawMode::Fill(_) | DrawMode::Stroke(_) => 1.0,
            DrawMode::FillAndStroke(..) => 2.0,
        };
        let mut outlines = 0.0;
        for glyph in run.glyphs() {
            let effort = match &**glyph {
                Glyph::Outline(_) => {
                    let em = props.transform * glyph.transform() * Affine::scale(UNITS.into());
                    outlines += em.determinant().abs();
                    0.0
                }
                Glyph::Type3(shape) => self.once(shape.cache_key(), props.paint.cache_key(), |inner| {
                    shape.interpret(inner, props.transform, glyph.transform(), &props.paint);
                }),
            };
            self.spend(times * (1.0 + effort));
        }
        // hayro paints all outlines of a run at once.
        if outlines > 0.0 {
            self.paint(&props.paint, || outlines);
            self.mask(props.soft_mask.as_ref());
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        self.spend(1.0);
        if let Image::Stencil(stencil) = &image {
            let size = f64::from(image.width()) * f64::from(image.height());
            let area = props.transform.determinant().abs() * size;
            // hayro shows the colour only together with the pixels; a few of them will do.
            stencil.with_stencil(|_, paint| self.paint(paint, || area), Some((1, 1)));
        }
        self.mask(props.soft_mask.as_ref());
    }

    fn push_clip_path(&mut self, _: &ClipPath) {
        self.spend(CLIP);
    }

    fn push_transparency_group(
        &mut self,
        _: f32,
        mask: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
        self.spend(1.0);
        self.mask(mask.as_ref());
    }

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}
