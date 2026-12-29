//! What is painted, in the order in which it is painted.

use std::sync::Arc;

use crate::{Coarse, Digest, FillRule, Point, Rect, Shape};

/// Red, green, blue and opacity as a screen shows them. A difference below one step cannot be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color(pub [u8; 4]);

/// Painted things, with the clips and groups they refer to. A page is one, and so are the content
/// of a soft mask, of a pattern and of a glyph drawn with paths.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub elements: Vec<Element>,
    pub clips: Vec<Clip>,
    pub groups: Vec<Group>,
    /// Nothing outside this box is seen.
    pub frame: Rect,
}

/// One painted thing.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub content: Content,
    /// `None` for an image, which brings its own colours.
    pub paint: Option<Paint>,
    pub blend: Blend,
    pub mask: Option<Arc<Mask>>,
    /// The box around what is painted, before any clip.
    pub ink: Rect,
    /// The innermost clip, an index into [`Drawing::clips`].
    pub clip: Option<u32>,
    /// The innermost group that has an effect, an index into [`Drawing::groups`].
    pub group: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    Glyph(Glyph),
    /// Lines and curves in page coordinates.
    Path {
        shape: Shape,
        mode: Mode,
    },
    Image(Image),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// What it looks like, whatever its font and its Unicode value claim.
    pub outline: Arc<Outline>,
    /// Takes the outline, in em with y upwards, to pt on the page: size, slant and rotation.
    pub matrix: [f32; 4],
    /// On the baseline.
    pub origin: Point,
    /// The origin of the glyph that follows without a space or a kern.
    pub end: Point,
    /// Height of an em on the page. A Type 3 font has no em of its own; there it is an estimate
    /// when the matrix gives a senseless one.
    pub size: f32,
    pub text: Text,
    pub mode: Mode,
}

/// The text a glyph stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
    /// The PDF does not say.
    Unknown,
    Char(char),
    /// Several characters, such as "ffi".
    String(Box<str>),
}

impl Text {
    /// Ligatures count as the letter they start with.
    pub(crate) fn first_char(&self) -> Option<char> {
        match self {
            Self::Unknown => None,
            Self::Char(char) => Some(*char),
            Self::String(text) => text.chars().next(),
        }
    }

    pub fn is_space(&self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Char(char) => char.is_whitespace(),
            Self::String(text) => text.chars().all(char::is_whitespace),
        }
    }
}

/// The look of a glyph, apart from place, size and colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// Equal digests look equal. Glyphs may differ in it by rounding alone; then their shapes or
    /// drawings tell.
    pub digest: Digest,
    /// In em, y upwards; `None` for a glyph without ink, such as a space.
    pub ink: Option<Rect>,
    /// Name of the font without the tag of a subset, where it is known.
    pub font: Option<Arc<str>>,
    /// In thousandths of an em, y upwards; not for a Type 3 font.
    pub shape: Option<Shape>,
    /// Only for a Type 3 font: its drawing, in thousandths of an em.
    pub drawing: Option<Drawing>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    /// The rule matters only where the shape overlaps itself.
    Fill(FillRule),
    /// In a box, since most things have none and a long document has millions of things.
    Stroke(Box<Stroke>),
    /// Text that can be searched but not seen, as behind a scan, or that serves as a clip.
    Invisible,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    /// The unit pen on the page: a matrix, since a stretched drawing stretches its pen.
    pub pen: [f32; 4],
    pub cap: Cap,
    pub join: Join,
    pub miter_limit: f32,
    /// Lengths of dashes and gaps in pt; empty for a solid line.
    pub dashes: Vec<f32>,
    pub dash_offset: f32,
}

impl Stroke {
    /// Width in pt; the mean one for a stretched pen. 0 is the thinnest line a screen can show.
    pub fn width(&self) -> f32 {
        let [a, b, c, d] = self.pen;
        (a * d - b * c).abs().sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    /// Pixels and transparency as a screen shows them, however they are stored. For an image in colours that
    /// need a profile, or in JPEG 2000: how it is stored, apart from lossless compression.
    pub digest: Digest,
    /// In pixels.
    pub size: [u32; 2],
    /// Takes the unit square, y downwards, to the page.
    pub matrix: [f32; 4],
    /// Where the top left corner of the image comes to stand.
    pub origin: Point,
    /// Only in a mask. A browser draws a soft shadow anew at each place, and then all pixels differ a
    /// little while the shadow looks the same.
    pub coarse: Option<Arc<Coarse>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Color(Color),
    Shading(Box<Shading>),
    Tiling(Arc<Tiling>),
}

/// A gradient or a mesh of colours.
#[derive(Debug, Clone, PartialEq)]
pub struct Shading {
    /// Kind, geometry, colours, background and transfer function.
    pub digest: Digest,
    pub matrix: [f32; 4],
    pub origin: Point,
    /// 0 to 255.
    pub opacity: u8,
}

/// A small drawing repeated over an area.
#[derive(Debug, Clone, PartialEq)]
pub struct Tiling {
    pub cell: Drawing,
    pub step: [f32; 2],
    pub matrix: [f32; 4],
    pub origin: Point,
    /// 0 to 255.
    pub opacity: u8,
}

/// Makes what it belongs to transparent in places. It stands on the page and not on the thing.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub kind: MaskKind,
    pub drawing: Drawing,
    pub background: Color,
    pub transfer: Option<Digest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskKind {
    /// Light means opaque.
    Luminosity,
    Alpha,
}

/// Things put together first and then painted as one. Only groups with an effect are listed.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// 0 to 255.
    pub opacity: u8,
    pub mask: Option<Arc<Mask>>,
    pub blend: Blend,
    pub isolated: bool,
    pub knockout: bool,
    /// The group around it.
    pub parent: Option<u32>,
}

/// Nothing outside the shape is painted.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub shape: Shape,
    pub rule: FillRule,
    /// The box around what this clip and all around it leave; `None` when they leave nothing.
    pub window: Option<Rect>,
    /// The clip around it.
    pub parent: Option<u32>,
}

/// How colours mix with what lies below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl Drawing {
    pub fn new(frame: Rect) -> Self {
        Self { elements: Vec::new(), clips: Vec::new(), groups: Vec::new(), frame }
    }

    /// The box around what can be seen of an element. `None` when clips or the frame hide it, or
    /// when it is invisible text. What lies on top of it is not looked at.
    pub fn visible(&self, element: &Element) -> Option<Rect> {
        let mode = match &element.content {
            Content::Glyph(glyph) => Some(&glyph.mode),
            Content::Path { mode, .. } => Some(mode),
            Content::Image(_) => None,
        };
        if mode == Some(&Mode::Invisible) {
            return None;
        }
        let shown = element.ink.intersection(&self.frame)?;
        match element.clip {
            Some(clip) => shown.intersection(&self.clips[clip as usize].window?),
            None => Some(shown),
        }
    }

    /// The clips that take something away from an element, from the inside out. The others have no
    /// part in how it looks.
    pub fn cutting(&self, element: &Element) -> impl Iterator<Item = &Clip> {
        let up = |clip: Option<u32>| clip.map(|i| &self.clips[i as usize]);
        let ink = element.ink;
        std::iter::successors(up(element.clip), move |clip| up(clip.parent))
            .filter(move |clip| !clip.shape.contains(clip.rule, &ink))
    }

    /// The groups an element is painted in, from the inside out.
    pub fn groups_of(&self, element: &Element) -> impl Iterator<Item = &Group> {
        let up = |group: Option<u32>| group.map(|i| &self.groups[i as usize]);
        std::iter::successors(up(element.group), move |group| up(group.parent))
    }

    /// Adds a clip inside `parent` and gives its index.
    pub fn push_clip(&mut self, shape: Shape, rule: FillRule, bounds: Rect, parent: Option<u32>) -> u32 {
        let window = match parent {
            Some(parent) => {
                self.clips[parent as usize].window.and_then(|window| window.intersection(&bounds))
            }
            None => Some(bounds),
        };
        self.clips.push(Clip { shape, rule, window, parent });
        (self.clips.len() - 1) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::{Blend, Color, Content, Drawing, Element, Mode, Paint};
    use crate::{FillRule, Rect, Segment, Shape};

    fn shape(rect: Rect) -> Shape {
        let [a, b, c, d] = rect.corners();
        Shape(vec![Segment::Move(a), Segment::Line(b), Segment::Line(c), Segment::Line(d), Segment::Close])
    }

    fn element(ink: Rect, clip: Option<u32>, mode: Mode) -> Element {
        Element {
            content: Content::Path { shape: shape(ink), mode },
            paint: Some(Paint::Color(Color([0, 0, 0, 255]))),
            blend: Blend::Normal,
            mask: None,
            ink,
            clip,
            group: None,
        }
    }

    #[test]
    fn clips_and_the_page_edge_limit_what_is_seen() {
        let fill = Mode::Fill(FillRule::NonZero);
        let mut page = Drawing::new(Rect::new(0.0, 0.0, 100.0, 100.0));
        let wide = Rect::new(0.0, 0.0, 60.0, 90.0);
        let outer = page.push_clip(shape(wide), FillRule::NonZero, wide, None);
        let narrow = Rect::new(20.0, 0.0, 200.0, 90.0);
        let inner = page.push_clip(shape(narrow), FillRule::NonZero, narrow, Some(outer));
        let ink = Rect::new(10.0, 10.0, 50.0, 30.0);
        let whole = element(ink, Some(outer), fill.clone());
        assert_eq!((page.visible(&whole), page.cutting(&whole).count()), (Some(ink), 0));
        let cut = element(ink, Some(inner), fill.clone());
        assert_eq!(page.visible(&cut), Some(Rect::new(20.0, 10.0, 50.0, 30.0)));
        assert_eq!(page.cutting(&cut).count(), 1);
        let hidden = element(Rect::new(70.0, 10.0, 80.0, 20.0), Some(inner), fill.clone());
        assert_eq!(page.visible(&hidden), None);
        let outside = element(Rect::new(110.0, 10.0, 120.0, 20.0), None, fill);
        assert_eq!(page.visible(&outside), None);
        assert_eq!(page.visible(&element(ink, None, Mode::Invisible)), None);
    }

    #[test]
    fn clips_without_a_common_area_leave_nothing() {
        let mut page = Drawing::new(Rect::EVERYWHERE);
        let (left, right) = (Rect::new(0.0, 0.0, 10.0, 10.0), Rect::new(20.0, 0.0, 30.0, 10.0));
        let outer = page.push_clip(shape(left), FillRule::NonZero, left, None);
        let inner = page.push_clip(shape(right), FillRule::NonZero, right, Some(outer));
        let innermost = page.push_clip(shape(left), FillRule::NonZero, left, Some(inner));
        assert_eq!(page.visible(&element(left, Some(innermost), Mode::Fill(FillRule::NonZero))), None);
    }
}
