//! Whether the groups, masks and clips of a drawing only went along when it got larger or smaller.
//! They stand on the page and not in the drawing, so its own colour and shape do not tell of them.

use difftych_model::{
    Clip, Content, Drawing, Element, Group, Image, Mask, Mode, Paint, Point, Rect, Segment, Shape,
};

use crate::look;

/// Something goes along with the edges of a drawing up to so much, in pt.
const NEAR: f32 = 0.15;
/// A browser puts boxes on whole pixels of 0.75 pt, but not their clips and gradients. So the two may go
/// ways that differ by so much, in pt.
const SNAP: f32 = 0.8;
/// So much may the brightness of a mask that was drawn anew differ, of 255, and at so many places on each
/// side is it looked at.
const LIGHT: f32 = 12.0;
const PLACES: usize = 24;
/// Nobody sees that a clip takes away so little more or less, in pt.
const UNSEEN: f32 = 1.0;

/// A drawing and the page or mask it stands in.
type Placed<'a> = (&'a Drawing, &'a Element);

/// How far the edges of a drawing moved: the first and the last one, across and down.
#[derive(Clone, Copy)]
pub struct Way(pub [[f32; 2]; 2]);

impl Way {
    /// Whether a place went as far as the drawing did there, which is some way between its two edges.
    fn takes(&self, from: Point, to: Point, near: f32) -> bool {
        let between = |[a, b]: [f32; 2], step: f32| (a.min(b) - near..=a.max(b) + near).contains(&step);
        between(self.0[0], to.x - from.x) && between(self.0[1], to.y - from.y)
    }

    fn takes_rect(&self, from: &Rect, to: &Rect, near: f32) -> bool {
        let [a, _, b, _] = from.corners();
        let [c, _, d, _] = to.corners();
        self.takes(a, c, near) && self.takes(b, d, near)
    }

    /// Where a place at the edge of `ink` comes to stand, or came from: it goes with the nearest edge.
    fn carry(&self, at: Point, ink: &Rect, back: bool) -> Point {
        let sign = if back { -1.0 } else { 1.0 };
        let step =
            |[a, b]: [f32; 2], from_start: f32, to_end: f32| sign * if from_start < to_end { a } else { b };
        Point::new(
            at.x + step(self.0[0], at.x - ink.left, ink.right - at.x),
            at.y + step(self.0[1], at.y - ink.top, ink.bottom - at.y),
        )
    }

    /// The way of a shape on a drawing: where it goes nearly along with an edge, its own step counts.
    fn of(&self, from: (&Shape, &Rect), to: (&Shape, &Rect)) -> Self {
        let (Some(a), Some(b)) = (from.0.bounds_in(from.1), to.0.bounds_in(to.1)) else { return *self };
        let own = [[b.left - a.left, b.right - a.right], [b.top - a.top, b.bottom - a.bottom]];
        let near = |step: f32, own: f32| if (step - own).abs() <= SNAP { own } else { step };
        Self([0, 1].map(|axis| [0, 1].map(|edge| near(self.0[axis][edge], own[axis][edge]))))
    }

    fn takes_shape(&self, from: &Shape, to: &Shape) -> bool {
        points(from, to).is_some_and(|points| points.iter().all(|(from, to)| self.takes(*from, *to, NEAR)))
    }
}

/// Whether two elements have the same groups, masks and clips, apart from the way they went.
pub fn goes_along(before: Placed<'_>, after: Placed<'_>, way: Way) -> bool {
    let has_none =
        |element: &Element| element.group.is_none() && element.mask.is_none() && element.clip.is_none();
    has_none(before.1) && has_none(after.1)
        || Dress { inks: [before.1.ink, after.1.ink], way }.is_same(before, after)
}

/// What lies on a drawing, whose boxes are `inks`, before and after. Outside of them nothing matters.
struct Dress {
    inks: [Rect; 2],
    way: Way,
}

impl Dress {
    fn is_same(&self, before: Placed<'_>, after: Placed<'_>) -> bool {
        let old: Vec<&Group> = before.0.groups_of(before.1).collect();
        let new: Vec<&Group> = after.0.groups_of(after.1).collect();
        old.len() == new.len()
            && old.iter().zip(&new).all(|(a, b)| self.same_group(a, b))
            && self.same_mask(before.1.mask.as_deref(), after.1.mask.as_deref())
            && self.same_clips(before, after)
    }

    fn same_group(&self, a: &Group, b: &Group) -> bool {
        (a.opacity, a.blend, a.isolated, a.knockout) == (b.opacity, b.blend, b.isolated, b.knockout)
            && self.same_mask(a.mask.as_deref(), b.mask.as_deref())
    }

    /// Upright boxes are looked at together, since a program may write one more or one less. The others
    /// count one by one.
    fn same_clips(&self, before: Placed<'_>, after: Placed<'_>) -> bool {
        let shown = |(drawing, element): Placed<'_>, ink: &Rect| drawing.visible(element)?.intersection(ink);
        let same_box = match (shown(before, &self.inks[0]), shown(after, &self.inks[1])) {
            (Some(old), Some(new)) => self.way.takes_rect(&old, &new, UNSEEN),
            (Some(one), None) | (None, Some(one)) => one.width().min(one.height()) <= NEAR,
            (None, None) => true,
        };
        let shaped = |(drawing, element): Placed<'_>, ink: &Rect| -> Vec<Clip> {
            let clips = drawing.cutting(element).filter(|clip| clip.shape.as_rect().is_none());
            clips.filter(|clip| !clip.shape.contains(clip.rule, &inner(ink))).cloned().collect()
        };
        if !same_box {
            return false;
        }
        let (old, new) = (shaped(before, &self.inks[0]), shaped(after, &self.inks[1]));
        let same = |(a, b): (&Clip, &Clip)| a.rule == b.rule && self.same_edge(&a.shape, &b.shape);
        old.len() == new.len() && old.iter().zip(&new).all(same)
    }

    /// Whether two shapes go along, or at least the parts of them that cross the drawing.
    fn same_edge(&self, a: &Shape, b: &Shape) -> bool {
        let inks = [inner(&self.inks[0]), inner(&self.inks[1])];
        let way = self.way.of((a, &inks[0]), (b, &inks[1]));
        let carry = |at| way.carry(at, &self.inks[0], false);
        let back = |at| way.carry(at, &self.inks[1], true);
        way.takes_shape(a, b) || a.runs_along_in(b, [&inks[0], &inks[1]], [&carry, &back], NEAR)
    }

    fn same_mask(&self, a: Option<&Mask>, b: Option<&Mask>) -> bool {
        let (Some(a), Some(b)) = (a, b) else { return a.is_none() && b.is_none() };
        let (old, new) = (&a.drawing, &b.drawing);
        (a.kind, a.background, a.transfer) == (b.kind, b.background, b.transfer)
            && old.elements.len() == new.elements.len()
            && old.elements.iter().zip(&new.elements).all(|(a, b)| {
                a.blend == b.blend
                    && self.same_paint(a.paint.as_ref(), b.paint.as_ref())
                    && self.same_content(&a.content, &b.content)
                    && self.is_same((old, a), (new, b))
            })
    }

    fn same_content(&self, a: &Content, b: &Content) -> bool {
        match (a, b) {
            (
                Content::Path { shape: a, mode: Mode::Fill(x) },
                Content::Path { shape: b, mode: Mode::Fill(y) },
            ) => {
                // The edge of what lies under the whole drawing, as the page does, cannot be seen.
                let covers = [a.contains(*x, &inner(&self.inks[0])), b.contains(*y, &inner(&self.inks[1]))];
                covers == [true; 2] || covers == [false; 2] && x == y && self.same_edge(a, b)
            }
            (Content::Path { shape: a, mode: x }, Content::Path { shape: b, mode: y }) => {
                look::same_mode(x, y) && self.way.takes_shape(a, b)
            }
            (Content::Image(a), Content::Image(b)) => self.same_image(a, b),
            (Content::Glyph(a), Content::Glyph(b)) => {
                a.outline.digest == b.outline.digest
                    && look::same_mode(&a.mode, &b.mode)
                    && self.way.takes(a.origin, b.origin, NEAR)
                    && self.way.takes(a.end, b.end, NEAR)
            }
            _ => false,
        }
    }

    fn same_image(&self, a: &Image, b: &Image) -> bool {
        let ends = |image: &Image| {
            let ([a, b, c, d], at) = (image.matrix, image.origin);
            [at, Point::new(at.x + a, at.y + b), Point::new(at.x + c, at.y + d)]
        };
        let mut ends = ends(a).into_iter().zip(ends(b));
        ends.all(|(from, to)| self.way.takes(from, to, SNAP))
            && (a.digest == b.digest || self.same_from_afar(a, b))
    }

    /// Whether an image that was drawn anew at another place or in another size looks the same.
    fn same_from_afar(&self, a: &Image, b: &Image) -> bool {
        let (Some(old), Some(new)) = (&a.coarse, &b.coarse) else { return false };
        let ink = &self.inks[1];
        let at = |n: usize| (n as f32 + 0.5) / PLACES as f32;
        let mut places = (0..PLACES * PLACES).map(|n| {
            Point::new(ink.left + at(n % PLACES) * ink.width(), ink.top + at(n / PLACES) * ink.height())
        });
        places.all(|to| {
            let from = into(self.way.carry(to, ink, true), (&a.matrix, a.origin));
            let (Some(from), Some(to)) = (from, into(to, (&b.matrix, b.origin))) else { return false };
            let pair = old.at(from.x, from.y).into_iter().zip(new.at(to.x, to.y));
            pair.into_iter().all(|(old, new)| (old - new).abs() <= LIGHT)
        })
    }

    fn same_paint(&self, a: Option<&Paint>, b: Option<&Paint>) -> bool {
        match (a, b) {
            (Some(Paint::Shading(a)), Some(Paint::Shading(b))) => {
                (a.digest, a.opacity) == (b.digest, b.opacity)
                    && self.inks[0].corners().iter().all(|corner| {
                        // Where the colour of this corner is now.
                        let to = carried(*corner, (&a.matrix, a.origin), (&b.matrix, b.origin));
                        to.is_some_and(|to| self.way.takes(*corner, to, SNAP))
                    })
            }
            (Some(Paint::Tiling(a)), Some(Paint::Tiling(b))) => look::same_pattern(a, b),
            _ => a == b,
        }
    }
}

/// A box without its very edge, so that what only touches it does not count.
fn inner(ink: &Rect) -> Rect {
    let [by, down] = [ink.width(), ink.height()].map(|side| NEAR.min(side / 2.0));
    Rect::new(ink.left + by, ink.top + down, ink.right - by, ink.bottom - down)
}

/// Where a place comes to stand when one matrix gives way to another one.
fn carried(at: Point, from: (&[f32; 4], Point), (to, origin): (&[f32; 4], Point)) -> Option<Point> {
    let place = into(at, from)?;
    let [a, b, c, d] = to;
    Some(Point::new(origin.x + place.x * a + place.y * c, origin.y + place.x * b + place.y * d))
}

/// The place that a matrix takes to a place on the page, if there is one.
fn into(at: Point, ([a, b, c, d], origin): (&[f32; 4], Point)) -> Option<Point> {
    let (x, y) = (at.x - origin.x, at.y - origin.y);
    let size = a * d - b * c;
    let place = Point::new((x * d - y * c) / size, (y * a - x * b) / size);
    (place.x.is_finite() && place.y.is_finite()).then_some(place)
}

/// The points of two shapes with the same segments, side by side.
pub fn points(before: &Shape, after: &Shape) -> Option<Vec<(Point, Point)>> {
    if before.0.len() != after.0.len() {
        return None;
    }
    let mut points = Vec::new();
    for pair in before.0.iter().zip(&after.0) {
        match pair {
            (Segment::Move(a), Segment::Move(b)) | (Segment::Line(a), Segment::Line(b)) => {
                points.push((*a, *b));
            }
            (Segment::Quad(a, b), Segment::Quad(c, d)) => points.extend([(*a, *c), (*b, *d)]),
            (Segment::Cubic(a, b, c), Segment::Cubic(d, e, f)) => {
                points.extend([(*a, *d), (*b, *e), (*c, *f)]);
            }
            (Segment::Close, Segment::Close) => {}
            _ => return None,
        }
    }
    Some(points)
}

#[cfg(test)]
mod tests {
    use super::{Way, goes_along};
    use difftych_model::{
        Blend, Color, Content, Drawing, Element, FillRule, Mode, Paint, Point, Rect, Segment, Shape,
    };

    const FILL: FillRule = FillRule::NonZero;

    /// A box with its corners cut off by so much.
    fn cut(area: Rect, by: f32) -> Shape {
        let Rect { left, top, right, bottom } = area;
        let points = [
            (left + by, top),
            (right - by, top),
            (right, top + by),
            (right, bottom - by),
            (right - by, bottom),
            (left + by, bottom),
            (left, bottom - by),
            (left, top + by),
        ];
        let line = |(x, y): (f32, f32)| Segment::Line(Point::new(x, y));
        let mut segments: Vec<Segment> = points.into_iter().map(line).collect();
        segments[0] = Segment::Move(Point::new(left + by, top));
        segments.push(Segment::Close);
        Shape(segments)
    }

    /// A box 100 pt wide and 60 pt high at a height, with a clip that begins at another one.
    fn page(top: f32, clip: f32, corner: f32) -> Drawing {
        let mut drawing = Drawing::new(Rect::new(0.0, 0.0, 400.0, 400.0));
        let area = |top: f32| Rect::new(50.0, top, 150.0, top + 60.0);
        let clip = drawing.push_clip(cut(area(clip), corner), FILL, area(clip), None);
        drawing.elements.push(Element {
            content: Content::Path { shape: cut(area(top), 0.0), mode: Mode::Fill(FILL) },
            paint: Some(Paint::Color(Color([255, 0, 0, 255]))),
            blend: Blend::Normal,
            mask: None,
            ink: area(top),
            clip: Some(clip),
            group: None,
        });
        drawing
    }

    #[test]
    fn a_clip_may_go_a_little_less_far_than_its_box_but_not_get_another_shape() {
        let before = page(100.0, 100.0, 15.0);
        let goes_with = |clip: f32, corner: f32| {
            let after = page(122.5, clip, corner);
            let way = Way([[0.0; 2], [22.5; 2]]);
            goes_along((&before, &before.elements[0]), (&after, &after.elements[0]), way)
        };
        assert!(goes_with(122.5, 15.0));
        assert!(goes_with(122.2, 15.0), "a browser puts only the box on whole pixels");
        assert!(!goes_with(125.0, 15.0), "the clip went further");
        assert!(!goes_with(100.0, 15.0), "the clip stayed");
        assert!(!goes_with(122.5, 17.0), "its corners are cut off by more");
        assert!(!goes_with(122.2, 13.0), "and by less");
    }
}
