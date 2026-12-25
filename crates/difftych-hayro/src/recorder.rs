//! Writes down what hayro would paint.

use std::collections::HashMap;
use std::sync::Arc;

use difftych_model::{
    Blend, Cap, Content, Digest, Drawing, Element, Glyph, Group, Hasher, Image, Mask, MaskKind, Mode,
    Outline, Paint, Point, Rect, Tiling,
};
use hayro_interpret::font::{self, GlyphRun, PositionedGlyph};
use hayro_interpret::hayro_cmap::WritingMode;
use hayro_interpret::hayro_syntax::object::{ObjectIdentifier, Stream};
use hayro_interpret::hayro_syntax::xref::XRef;
use hayro_interpret::kurbo::{self, Affine, BezPath, Shape as _};
use hayro_interpret::pattern::Pattern;
use hayro_interpret::shading::ShadingType;
use hayro_interpret::{
    self as hayro, BlendMode, CacheKey, ClipPath, Device, DrawMode, DrawProps, ImageDrawProps,
    InterpreterCache, MaskType, SoftMask,
};

use crate::content::Contents;
use crate::convert;
use crate::outlines::{self, Outlines, UNITS};
use crate::whole::Known;

/// What pages of one document share. Never use it for two documents: hayro's keys and the numbers
/// of objects are those of one.
pub(crate) struct Caches<'a> {
    pub(crate) interpreter: InterpreterCache<'a>,
    pub(crate) outlines: Outlines,
    pub(crate) whole: Known,
    masks: HashMap<u128, Arc<Mask>>,
    tilings: HashMap<u128, Arc<Tiling>>,
    contents: Contents<'a>,
    images: HashMap<ObjectIdentifier, Digest>,
    /// By the place of the shading in memory. It is kept, so the place is not used again.
    shadings: HashMap<*const ShadingType, (Arc<ShadingType>, Digest)>,
}

impl<'a> Caches<'a> {
    pub(crate) fn new(xref: &'a XRef) -> Self {
        Self {
            interpreter: InterpreterCache::new(),
            outlines: Outlines::default(),
            whole: Known::default(),
            masks: HashMap::new(),
            tilings: HashMap::new(),
            contents: Contents::new(xref, true),
            images: HashMap::new(),
            shadings: HashMap::new(),
        }
    }
}

pub(crate) struct Recorder<'c, 'a> {
    caches: &'c mut Caches<'a>,
    drawing: Drawing,
    clips: Vec<u32>,
    groups: Vec<Option<u32>>,
    /// In a glyph: hayro hands on the mask and the blend mode of the text, but these belong to the
    /// place of the text and are written down there.
    in_glyph: bool,
}

/// What a thing is painted with.
struct Look {
    paint: Option<Paint>,
    blend: Blend,
    mask: Option<Arc<Mask>>,
}

impl<'c, 'a> Recorder<'c, 'a> {
    pub(crate) fn new(caches: &'c mut Caches<'a>, frame: Rect) -> Self {
        Self { caches, drawing: Drawing::new(frame), clips: Vec::new(), groups: Vec::new(), in_glyph: false }
    }

    pub(crate) fn inside_glyph(caches: &'c mut Caches<'a>) -> Self {
        Self { in_glyph: true, ..Self::new(caches, Rect::EVERYWHERE) }
    }

    pub(crate) fn finish(self) -> Drawing {
        self.drawing
    }

    fn push(&mut self, content: Content, look: &Look, ink: Rect) {
        self.drawing.elements.push(Element {
            content,
            paint: look.paint.clone(),
            blend: look.blend,
            mask: look.mask.clone(),
            ink,
            clip: self.clips.last().copied(),
            group: self.groups.last().copied().flatten(),
        });
    }

    fn look(&mut self, props: &DrawProps<'a>) -> Look {
        let paint = Some(self.paint(&props.paint));
        if self.in_glyph {
            return Look { paint, blend: Blend::Normal, mask: None };
        }
        let mask = props.soft_mask.as_ref().map(|mask| self.mask(mask));
        Look { paint, blend: convert::blend(props.blend_mode), mask }
    }

    fn paint(&mut self, paint: &hayro::Paint<'a>) -> Paint {
        let pattern = match paint {
            hayro::Paint::Color(color) => return Paint::Color(convert::color(color.to_rgba())),
            hayro::Paint::Pattern(pattern) => pattern,
        };
        match &**pattern {
            Pattern::Shading(pattern) => {
                let kind = &pattern.shading.shading_type;
                let new = || (Arc::clone(kind), convert::shading_digest(&pattern.shading));
                let (_, content) = self.caches.shadings.entry(Arc::as_ptr(kind)).or_insert_with(new);
                Paint::Shading(convert::shading(pattern, *content))
            }
            Pattern::Tiling(pattern) => {
                let key = pattern.cache_key();
                if let Some(known) = self.caches.tilings.get(&key) {
                    return Paint::Tiling(Arc::clone(known));
                }
                let mut cell = Recorder::new(&mut *self.caches, convert::rect(pattern.bbox));
                pattern.interpret(&mut cell, Affine::IDENTITY);
                let (matrix, origin) = convert::split(pattern.matrix);
                let tiling = Arc::new(Tiling {
                    cell: cell.finish(),
                    step: [pattern.x_step, pattern.y_step],
                    matrix,
                    origin,
                    opacity: convert::opacity(pattern.opacity),
                });
                self.caches.tilings.insert(key, Arc::clone(&tiling));
                Paint::Tiling(tiling)
            }
        }
    }

    fn mask(&mut self, mask: &SoftMask<'a>) -> Arc<Mask> {
        let key = mask.cache_key();
        if let Some(known) = self.caches.masks.get(&key) {
            return Arc::clone(known);
        }
        let mut content = Recorder::new(&mut *self.caches, Rect::EVERYWHERE);
        mask.interpret(&mut content);
        let transfer = mask.transfer_function().map(|function| {
            let mut values: Vec<u8> = (0..=255).collect();
            function.apply_to(&mut values);
            let mut hasher = Hasher::default();
            hasher.bytes(&values);
            hasher.finish()
        });
        let new = Arc::new(Mask {
            kind: match mask.mask_type() {
                MaskType::Luminosity => MaskKind::Luminosity,
                MaskType::Alpha => MaskKind::Alpha,
            },
            drawing: content.finish(),
            background: convert::color(mask.background_color().to_rgba()),
            transfer,
        });
        self.caches.masks.insert(key, Arc::clone(&new));
        new
    }

    fn glyph(&mut self, glyph: &PositionedGlyph<'a>, vertical: bool, props: &DrawProps<'a>) -> Glyph {
        let transform = props.transform * glyph.transform();
        let (outline, width): (Arc<Outline>, _) = match &**glyph {
            font::Glyph::Outline(shape) => (outlines::outline(self.caches, shape), shape.advance_width()),
            font::Glyph::Type3(shape) => {
                (outlines::drawn(self.caches, shape, &props.paint), shape.advance_width())
            }
        };
        let (matrix, origin) = convert::split(transform);
        // hayro does not tell how far a glyph of a vertical font goes; an em is usual.
        let next = if vertical {
            kurbo::Point::new(0.0, f64::from(-UNITS))
        } else {
            kurbo::Point::new(width.unwrap_or_default().into(), 0.0)
        };
        Glyph {
            outline,
            matrix: matrix.map(|value| value * UNITS),
            origin,
            end: convert::point(transform * next),
            size: matrix[2].hypot(matrix[3]) * UNITS,
            text: outlines::text(glyph),
            mode: Mode::Invisible,
        }
    }

    fn image_digest(&mut self, stream: &Stream<'_>) -> Digest {
        let id = stream.obj_id();
        // Images inside the content of a page are no objects and have the number 0.
        if id.obj_number != 0
            && let Some(known) = self.caches.images.get(&id)
        {
            return *known;
        }
        let raw = || {
            let mut hasher = Hasher::default();
            hasher.bytes(&stream.raw_data());
            hasher.finish()
        };
        let digest = self.caches.contents.stream(stream).unwrap_or_else(raw);
        self.caches.images.insert(id, digest);
        digest
    }
}

/// The ways of painting; hayro may name two at once.
fn modes(mode: &DrawMode, transform: Affine) -> Vec<Mode> {
    let fill = |rule: &hayro::FillRule| Mode::Fill(convert::fill_rule(*rule));
    let stroke = |props: &hayro::StrokeProps| Mode::Stroke(convert::stroke(props, transform));
    match mode {
        DrawMode::Fill(rule) => vec![fill(rule)],
        DrawMode::Stroke(props) => vec![stroke(props)],
        DrawMode::FillAndStroke(rule, props) => vec![fill(rule), stroke(props)],
        DrawMode::Invisible => vec![Mode::Invisible],
    }
}

/// The box around a glyph. One without ink has its stretch of the baseline.
fn glyph_ink(glyph: &Glyph) -> Rect {
    let Some(ink) = glyph.outline.ink else {
        return Rect::around([glyph.origin, glyph.end]).unwrap_or_default();
    };
    let [a, b, c, d] = glyph.matrix;
    let corners = ink
        .corners()
        .map(|Point { x, y }| Point::new(glyph.origin.x + a * x + c * y, glyph.origin.y + b * x + d * y));
    let ink = Rect::around(corners).unwrap_or_default();
    match &glyph.mode {
        Mode::Stroke(stroke) => ink.grown(stroke.width() / 2.0),
        _ => ink,
    }
}

impl<'a> Device<'a> for Recorder<'_, 'a> {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        // Moves alone draw nothing, whatever the pen; pdfTeX and TikZ write such paths.
        if path.elements().iter().all(|part| matches!(part, kurbo::PathEl::MoveTo(_))) {
            return;
        }
        let path = props.transform * path;
        let look = self.look(&props);
        // A line without length is a dot for a pen with round or square ends, and nothing otherwise.
        // hayro makes such a line 0.0001 long, and fills a single place with one.
        let bounds = path.control_box();
        let has_length = bounds.width().max(bounds.height()) >= 0.001;
        for mode in modes(draw_mode, props.transform) {
            if !has_length && !matches!(&mode, Mode::Stroke(pen) if pen.cap != Cap::Butt) {
                continue;
            }
            let ink = convert::ink(&path, &mode);
            self.push(Content::Path { shape: convert::shape(&path), mode }, &look, ink);
        }
    }

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, draw_mode: &DrawMode) {
        let vertical = matches!(run.writing_mode(), WritingMode::Vertical);
        let look = self.look(&props);
        for mode in modes(draw_mode, props.transform) {
            for glyph in run.glyphs() {
                let glyph = Glyph { mode: mode.clone(), ..self.glyph(glyph, vertical, &props) };
                let ink = glyph_ink(&glyph);
                self.push(Content::Glyph(glyph), &look, ink);
            }
        }
    }

    fn draw_image(&mut self, image: hayro::Image<'a, '_>, props: ImageDrawProps<'a>) {
        let (digest, paint) = match &image {
            hayro::Image::Raster(image) => (self.image_digest(image.stream()), None),
            hayro::Image::Stencil(image) => {
                let mut paint = None;
                // hayro shows the colour only together with the pixels; a few of them will do.
                image.with_stencil(|_, with| paint = Some(self.paint(with)), Some((1, 1)));
                (self.image_digest(image.stream()), paint)
            }
        };
        let size = [image.width(), image.height()];
        // hayro places pixels; the model places the whole image.
        let transform = props.transform * Affine::scale_non_uniform(size[0].into(), size[1].into());
        let (matrix, origin) = convert::split(transform);
        let ink = transform.transform_rect_bbox(kurbo::Rect::new(0.0, 0.0, 1.0, 1.0));
        let look = Look {
            paint,
            blend: convert::blend(props.blend_mode),
            mask: props.soft_mask.as_ref().map(|mask| self.mask(mask)),
        };
        let image = Image { digest, size, matrix, origin };
        self.push(Content::Image(image), &look, convert::rect(ink));
    }

    fn push_clip_path(&mut self, clip: &ClipPath) {
        let bounds = convert::rect(clip.path.bounding_box());
        let parent = self.clips.last().copied();
        let shape = convert::shape(&clip.path);
        self.clips.push(self.drawing.push_clip(shape, convert::fill_rule(clip.fill), bounds, parent));
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push_transparency_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        blend: BlendMode,
        isolated: bool,
        knockout: bool,
    ) {
        let parent = self.groups.last().copied().flatten();
        let opacity = convert::opacity(opacity);
        if opacity == 255 && mask.is_none() && blend == BlendMode::Normal {
            // Such a group changes nothing by itself, and hayro makes one around every image.
            self.groups.push(parent);
            return;
        }
        let mask = mask.as_ref().map(|mask| self.mask(mask));
        let blend = convert::blend(blend);
        self.drawing.groups.push(Group { opacity, mask, blend, isolated, knockout, parent });
        self.groups.push(Some((self.drawing.groups.len() - 1) as u32));
    }

    fn pop_transparency_group(&mut self) {
        self.groups.pop();
    }
}
