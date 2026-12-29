//! Whether two drawings look the same to a reader: the same things at the same places, whatever
//! order they are painted in, unless that shows.

use std::cell::RefCell;
use std::collections::HashMap;

use difftych_model::{
    Clip, Color, Content, Digest, Drawing, Element, Glyph, Group, Image, Mask, Mode, Outline, Paint, Point,
    Rect, Segment, Shape, Stroke, Tiling,
};

/// Places that differ by less are the same, in pt. Rounding moves each side by up to 0.015.
const NEAR: f32 = 0.03;
/// The same for numbers that are multiplied with a size, such as those of a matrix: over 100 pt
/// they make 0.03 pt.
const NEAR_FACTOR: f32 = 0.0003;
/// The same for glyphs, in thousandths of an em. In a font of another format 86.8 may be 86.797, and hayro
/// cuts off what comes after the point.
const NEAR_EM: f32 = 1.0;
/// The same when a thing moved: the rounding of its old and its new place adds up.
const NEAR_MOVED: f32 = 0.06;
/// The same for the drawings of Type 3 glyphs that another program wrote anew.
const NEAR_SCALED: f32 = 2.0;
/// TeX with microtype makes the letters of a line up to 2 % wider or narrower to fill it, which nobody
/// sees. From the narrowest line to the widest one that is 4.1 %, so 4.3 %
/// are allowed.
const STRETCH: f32 = 0.043;

/// An element with the part of its box that can be seen.
#[derive(Clone, Copy)]
pub struct Seen<'a> {
    pub element: &'a Element,
    pub area: Rect,
}

/// What a reader can see of a drawing: nothing invisible, clipped away, fully transparent or
/// without ink.
pub fn seen(drawing: &Drawing) -> impl Iterator<Item = Seen<'_>> {
    drawing.elements.iter().filter_map(|element| Some(Seen { element, area: area(drawing, element)? }))
}

/// The part of an element that a reader can see.
pub fn area(drawing: &Drawing, element: &Element) -> Option<Rect> {
    let inked = match &element.content {
        Content::Glyph(glyph) => glyph.outline.ink.is_some() || glyph.outline.drawing.is_some(),
        _ => true,
    };
    let clear = matches!(element.paint, Some(Paint::Color(Color([_, _, _, 0]))));
    drawing.visible(element).filter(|_| inked && !clear)
}

/// Whether two pages, or two parts of pages, look the same.
pub fn same(before: &Drawing, after: &Drawing) -> bool {
    same_within(before, after, NEAR)
}

fn same_within(before: &Drawing, after: &Drawing, near: f32) -> bool {
    let (old, new): (Vec<_>, Vec<_>) = (seen(before).collect(), seen(after).collect());
    if old.len() != new.len() {
        return false;
    }
    let sides = Drawings { before, after, near, by: Point::new(0.0, 0.0) };
    if old.iter().zip(&new).all(|(old, new)| sides.same_element(old, new)) {
        return true;
    }
    sides.partners(&old, &new).is_some_and(|partners| keeps_what_lies_on_top(&old, &partners))
}

/// Whether an element looks the same on another page or at another place, `by` further on.
pub fn same_moved(before: (&Drawing, &Element), after: (&Drawing, &Element), by: Point) -> bool {
    let sides = Drawings { before: before.0, after: after.0, near: NEAR_MOVED, by };
    let area = |(drawing, element): (&Drawing, &Element)| drawing.visible(element);
    let (Some(a), Some(b)) = (area(before), area(after)) else { return false };
    sides.same_rect(&a, &b)
        && sides.same_content(&before.1.content, &after.1.content)
        && sides.same_dress(before.1, after.1)
}

/// Glyphs with other digests that were compared, with the answer.
#[derive(Debug, Default)]
pub struct Letters(RefCell<HashMap<(Digest, Digest, i32), bool>>);

impl Letters {
    /// Whether two glyphs look the same on the page. A program that writes a PDF anew may draw a
    /// Type 3 glyph larger and shrink it with the matrix.
    fn same(&self, a: &Glyph, b: &Glyph) -> bool {
        let factor = NEAR_FACTOR * a.size.max(1.0);
        let same_height =
            same_matrix(&[0.0, 0.0, a.matrix[2], a.matrix[3]], &[0.0, 0.0, b.matrix[2], b.matrix[3]], factor);
        let wide = factor.max(STRETCH * a.matrix[0].hypot(a.matrix[1]));
        let same_width =
            same_matrix(&[a.matrix[0], a.matrix[1], 0.0, 0.0], &[b.matrix[0], b.matrix[1], 0.0, 0.0], wide);
        if a.outline.digest == b.outline.digest {
            return same_height && same_width;
        }
        if a.outline.shape.is_some() && b.outline.shape.is_some() {
            let key = (a.outline.digest, b.outline.digest, 1000);
            let is_same = || same_outline(&a.outline, &b.outline);
            return same_height && same_width && *self.0.borrow_mut().entry(key).or_insert_with(is_same);
        }
        let (Some(old), Some(new)) = (&a.outline.drawing, &b.outline.drawing) else { return false };
        let length = |glyph: &Glyph| glyph.matrix[2].hypot(glyph.matrix[3]);
        let larger = length(a) / length(b);
        let as_large = b.matrix.map(|number| number * larger);
        if !larger.is_finite() || !same_matrix(&a.matrix, &as_large, wide) {
            return false;
        }
        let key = (a.outline.digest, b.outline.digest, (larger * 1000.0).round() as i32);
        *self
            .0
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| same_within(old, &scaled(new, 1.0 / larger), NEAR_SCALED))
    }
}

/// The shapes of a drawing, larger by a factor.
fn scaled(drawing: &Drawing, by: f32) -> Drawing {
    let at = |point: &Point| Point::new(point.x * by, point.y * by);
    let mut elements = drawing.elements.clone();
    for element in &mut elements {
        let ink = element.ink;
        element.ink = Rect::new(ink.left * by, ink.top * by, ink.right * by, ink.bottom * by);
        element.clip = None;
        if let Content::Path { shape, .. } = &mut element.content {
            for segment in &mut shape.0 {
                *segment = match segment {
                    Segment::Move(a) => Segment::Move(at(a)),
                    Segment::Line(a) => Segment::Line(at(a)),
                    Segment::Quad(a, b) => Segment::Quad(at(a), at(b)),
                    Segment::Cubic(a, b, c) => Segment::Cubic(at(a), at(b), at(c)),
                    Segment::Close => Segment::Close,
                };
            }
        }
    }
    Drawing { elements, ..Drawing::new(Rect::EVERYWHERE) }
}

/// The same for the glyphs of a word, given in the order of reading. Its letters may be stretched
/// a little along the line.
pub fn same_word(
    before: (&Drawing, &[u32]),
    after: (&Drawing, &[u32]),
    by: Point,
    letters: &Letters,
) -> bool {
    let sides = Drawings { before: before.0, after: after.0, near: NEAR_MOVED, by };
    let seen = |(drawing, elements): (&'_ Drawing, &'_ [u32])| -> Vec<usize> {
        let index = elements.iter().map(|i| *i as usize);
        index.filter(|i| drawing.visible(&drawing.elements[*i]).is_some()).collect()
    };
    let (old, new) = (seen(before), seen(after));
    let origin = |drawing: &Drawing, indices: &[usize]| {
        indices.first().and_then(|i| match &drawing.elements[*i].content {
            Content::Glyph(glyph) => Some(glyph.origin),
            _ => None,
        })
    };
    let Some(start) = origin(before.0, &old) else { return old.is_empty() && new.is_empty() };
    old.len() == new.len()
        && old.iter().zip(&new).all(|(i, j)| {
            let (a, b) = (&before.0.elements[*i], &after.0.elements[*j]);
            match (&a.content, &b.content) {
                (Content::Glyph(x), Content::Glyph(y)) => {
                    sides.same_letter(x, y, start) && letters.same(x, y) && sides.same_dress(a, b)
                }
                _ => false,
            }
        })
}

/// Whether two words that say something else are written in the same way: of one size and colour, and
/// each letter that stands in both looks the same there. `is_loose` lets the letters differ.
pub fn same_writing(
    before: (&Drawing, &[u32]),
    after: (&Drawing, &[u32]),
    letters: &Letters,
    is_loose: bool,
) -> bool {
    let sides = Drawings { before: before.0, after: after.0, near: NEAR_MOVED, by: Point::new(0.0, 0.0) };
    let glyphs = |(drawing, elements): (&'_ Drawing, &[u32])| -> Vec<usize> {
        let index = elements.iter().map(|i| *i as usize);
        index.filter(|i| matches!(drawing.elements[*i].content, Content::Glyph(_))).collect()
    };
    let (old, new) = (glyphs(before), glyphs(after));
    let same = |i: &usize, j: &usize| {
        let (a, b) = (&before.0.elements[*i], &after.0.elements[*j]);
        let (Content::Glyph(x), Content::Glyph(y)) = (&a.content, &b.content) else { return false };
        a.blend == b.blend
            && sides.same_paint(a.paint.as_ref(), b.paint.as_ref())
            && (x.size - y.size).abs() < 0.05
            && (is_loose || x.text != y.text || letters.same(x, y))
    };
    let of_one_letter =
        |i: &usize, j: &usize| match (&before.0.elements[*i].content, &after.0.elements[*j].content) {
            (Content::Glyph(x), Content::Glyph(y)) => x.text == y.text,
            _ => false,
        };
    // Letters that stand on one side only are held against the first one of the other side.
    old.iter().all(|i| new.iter().find(|j| of_one_letter(i, j)).or(new.first()).is_some_and(|j| same(i, j)))
        && new
            .iter()
            .all(|j| old.iter().find(|i| of_one_letter(i, j)).or(old.first()).is_some_and(|i| same(i, j)))
}

/// Whether two shapes are painted in the same way, whatever their size. Their groups, masks and clips are
/// not looked at.
pub fn same_style(before: &Element, after: &Element) -> bool {
    let (Content::Path { mode: a, .. }, Content::Path { mode: b, .. }) = (&before.content, &after.content)
    else {
        return false;
    };
    let nothing = Drawing::new(Rect::EVERYWHERE);
    same_mode(a, b)
        && before.blend == after.blend
        && still(&nothing).same_paint(before.paint.as_ref(), after.paint.as_ref())
}

/// Whether two ways of painting are the same.
pub fn same_mode(before: &Mode, after: &Mode) -> bool {
    still(&Drawing::new(Rect::EVERYWHERE)).same_mode(before, after)
}

/// Whether two patterns look the same, wherever they start.
pub fn same_pattern(before: &Tiling, after: &Tiling) -> bool {
    let nothing = Drawing::new(Rect::EVERYWHERE);
    let by = Point::new(NEAR_MOVED, 0.0);
    Drawings { by, ..still(&nothing) }.same_tiling(before, after)
}

/// Compares what has no part in a drawing.
fn still(nothing: &Drawing) -> Drawings<'_> {
    Drawings { before: nothing, after: nothing, near: NEAR_MOVED, by: Point::new(0.0, 0.0) }
}

/// Whether two paints that cover the whole page look the same.
pub fn same_ground(before: &[Paint], after: &[Paint]) -> bool {
    all_same(before.iter(), after.iter(), |a, b| match (a, b) {
        (Paint::Shading(a), Paint::Shading(b)) => (a.digest, a.opacity) == (b.digest, b.opacity),
        (Paint::Tiling(a), Paint::Tiling(b)) => {
            a.opacity == b.opacity && same_within(&a.cell, &b.cell, NEAR_MOVED)
        }
        _ => a == b,
    })
}

struct Drawings<'a> {
    before: &'a Drawing,
    after: &'a Drawing,
    near: f32,
    /// How far what is compared moved from before to after.
    by: Point,
}

impl Drawings<'_> {
    /// For each earlier element its later partner, or nothing when one lacks a partner.
    fn partners(&self, old: &[Seen<'_>], new: &[Seen<'_>]) -> Option<Vec<usize>> {
        // Cells are wider than the tolerance, so a partner is in the same cell or a neighbour.
        let cell =
            |area: &Rect| [area.left, area.top].map(|place| (place / (4.0 * self.near)).floor() as i64);
        let mut places: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
        for (j, one) in new.iter().enumerate() {
            places.entry(cell(&one.area)).or_default().push(j);
        }
        let mut used = vec![false; new.len()];
        old.iter()
            .map(|one| {
                let [x, y] = cell(&one.area);
                let near = (x - 1..=x + 1).flat_map(|x| (y - 1..=y + 1).map(move |y| [x, y]));
                let near = near.filter_map(|cell| places.get(&cell)).flatten().copied();
                let partner = near.filter(|j| !used[*j] && self.same_element(one, &new[*j])).min()?;
                used[partner] = true;
                Some(partner)
            })
            .collect()
    }

    fn same_element(&self, old: &Seen<'_>, new: &Seen<'_>) -> bool {
        let (a, b) = (old.element, new.element);
        self.same_rect(&old.area, &new.area)
            && self.same_content(&a.content, &b.content)
            && self.same_dress(a, b)
    }

    /// Whether colours, clips, masks and groups are the same.
    fn same_dress(&self, a: &Element, b: &Element) -> bool {
        a.blend == b.blend
            && self.same_paint(a.paint.as_ref(), b.paint.as_ref())
            && self.same_mask(a.mask.as_deref(), b.mask.as_deref())
            && all_same(self.before.cutting(a), self.after.cutting(b), |a, b| self.same_clip(a, b))
            && all_same(self.before.groups_of(a), self.after.groups_of(b), |a, b| self.same_group(a, b))
    }

    fn same_content(&self, a: &Content, b: &Content) -> bool {
        match (a, b) {
            (Content::Glyph(a), Content::Glyph(b)) => self.same_glyph(a, b),
            (Content::Path { shape: a, mode: x }, Content::Path { shape: b, mode: y }) => {
                self.same_mode(x, y)
                    && (self.same_shape(a, b) || matches!(x, Mode::Fill(_)) && self.same_outline(a, b))
            }
            (Content::Image(a), Content::Image(b)) => self.same_image(a, b),
            _ => false,
        }
    }

    fn same_glyph(&self, a: &Glyph, b: &Glyph) -> bool {
        self.same_point(a.origin, b.origin)
            && same_matrix(&a.matrix, &b.matrix, NEAR_FACTOR * a.size.max(1.0))
            && self.same_mode(&a.mode, &b.mode)
            && same_outline(&a.outline, &b.outline)
    }

    /// The same for a letter in a word that starts at `start`.
    fn same_letter(&self, a: &Glyph, b: &Glyph, start: Point) -> bool {
        let far = (a.origin.x - start.x).hypot(a.origin.y - start.y);
        let near = self.near + STRETCH * far;
        (a.origin.x + self.by.x - b.origin.x).abs() <= near
            && (a.origin.y + self.by.y - b.origin.y).abs() <= near
            && self.same_mode(&a.mode, &b.mode)
    }

    fn same_image(&self, a: &Image, b: &Image) -> bool {
        // The matrix takes a square of size 1 to the page, so its numbers are lengths in pt.
        a.digest == b.digest
            && self.same_point(a.origin, b.origin)
            && same_matrix(&a.matrix, &b.matrix, self.near)
    }

    fn same_mode(&self, a: &Mode, b: &Mode) -> bool {
        match (a, b) {
            (Mode::Stroke(a), Mode::Stroke(b)) => self.same_stroke(a, b),
            _ => a == b,
        }
    }

    fn same_stroke(&self, a: &Stroke, b: &Stroke) -> bool {
        let same_dashes = all_same(a.dashes.iter(), b.dashes.iter(), |a, b| self.same_length(*a, *b));
        (a.cap, a.join, a.miter_limit) == (b.cap, b.join, b.miter_limit)
            && self.same_pen(&a.pen, &b.pen)
            && same_dashes
            && (a.dashes.is_empty() || self.same_length(a.dash_offset, b.dash_offset))
    }

    /// A pen has no upper side, so another sign of its numbers may draw the same.
    fn same_pen(&self, a: &[f32; 4], b: &[f32; 4]) -> bool {
        let size = |pen: &[f32; 4]| pen.iter().map(|number| number.abs()).fold(0.0, f32::max);
        // The shape of the round tip: the matrix times itself, turned.
        let tip = |[a, b, c, d]: &[f32; 4]| [a * a + c * c, a * b + c * d, 0.0, b * b + d * d];
        same_matrix(a, b, self.near) || same_matrix(&tip(a), &tip(b), self.near * size(a).max(size(b)))
    }

    fn same_paint(&self, a: Option<&Paint>, b: Option<&Paint>) -> bool {
        match (a, b) {
            (Some(Paint::Color(a)), Some(Paint::Color(b))) => a == b,
            (Some(Paint::Shading(a)), Some(Paint::Shading(b))) => {
                (a.digest, a.opacity) == (b.digest, b.opacity)
                    && same_matrix(&a.matrix, &b.matrix, NEAR_FACTOR)
                    && self.same_point(a.origin, b.origin)
            }
            (Some(Paint::Tiling(a)), Some(Paint::Tiling(b))) => self.same_tiling(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    fn same_tiling(&self, a: &Tiling, b: &Tiling) -> bool {
        a.opacity == b.opacity
            && all_same(a.step.iter(), b.step.iter(), |a, b| self.same_length(*a, *b))
            && same_matrix(&a.matrix, &b.matrix, NEAR_FACTOR)
            // A pattern may stay while what it fills moves.
            && (self.by != Point::new(0.0, 0.0) || self.same_point(a.origin, b.origin))
            && same_within(&a.cell, &b.cell, self.near)
    }

    fn same_mask(&self, a: Option<&Mask>, b: Option<&Mask>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => {
                (a.kind, a.background, a.transfer) == (b.kind, b.background, b.transfer)
                    && self.same_mask_drawing(&a.drawing, &b.drawing)
            }
            (None, None) => true,
            _ => false,
        }
    }

    fn same_mask_drawing(&self, a: &Drawing, b: &Drawing) -> bool {
        if self.by == Point::new(0.0, 0.0) {
            return same_within(a, b, self.near);
        }
        // What the mask shows moves with it, but not the edge of the page around it.
        let inside = Drawings { before: a, after: b, near: self.near, by: self.by };
        let still = Drawings { before: a, after: b, near: self.near, by: Point::new(0.0, 0.0) };
        all_same(a.elements.iter(), b.elements.iter(), |a, b| {
            let page = a.ink.contains(&self.before.frame, 1.0) && b.ink.contains(&self.after.frame, 1.0);
            let sides = if page { &still } else { &inside };
            sides.same_content(&a.content, &b.content) && sides.same_paint(a.paint.as_ref(), b.paint.as_ref())
        })
    }

    fn same_clip(&self, a: &Clip, b: &Clip) -> bool {
        a.rule == b.rule && self.same_shape(&a.shape, &b.shape)
    }

    fn same_group(&self, a: &Group, b: &Group) -> bool {
        (a.opacity, a.blend, a.isolated, a.knockout) == (b.opacity, b.blend, b.isolated, b.knockout)
            && self.same_mask(a.mask.as_deref(), b.mask.as_deref())
    }

    /// Whether two filled shapes that are written down in another way cover the same.
    fn same_outline(&self, a: &Shape, b: &Shape) -> bool {
        a.0.len() != b.0.len() && a.runs_along(b, self.by, self.near)
    }

    fn same_shape(&self, a: &Shape, b: &Shape) -> bool {
        if let (Some(a), Some(b)) = (a.as_rect(), b.as_rect()) {
            return self.same_rect(&a, &b);
        }
        let near = |a: &Point, b: &Point| self.same_point(*a, *b);
        all_same(a.0.iter(), b.0.iter(), |a, b| match (a, b) {
            (Segment::Move(a), Segment::Move(b)) | (Segment::Line(a), Segment::Line(b)) => near(a, b),
            (Segment::Quad(a, b), Segment::Quad(c, d)) => near(a, c) && near(b, d),
            (Segment::Cubic(a, b, c), Segment::Cubic(d, e, f)) => near(a, d) && near(b, e) && near(c, f),
            (Segment::Close, Segment::Close) => true,
            _ => false,
        })
    }

    fn same_rect(&self, a: &Rect, b: &Rect) -> bool {
        self.same_point(Point::new(a.left, a.top), Point::new(b.left, b.top))
            && self.same_point(Point::new(a.right, a.bottom), Point::new(b.right, b.bottom))
    }

    fn same_point(&self, a: Point, b: Point) -> bool {
        self.same_length(a.x + self.by.x, b.x) && self.same_length(a.y + self.by.y, b.y)
    }

    fn same_length(&self, a: f32, b: f32) -> bool {
        (a - b).abs() <= self.near
    }
}

fn same_matrix(a: &[f32; 4], b: &[f32; 4], near: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= near)
}

/// Digests of glyphs may differ by rounding alone; then their shapes or drawings tell.
pub fn same_outline(a: &Outline, b: &Outline) -> bool {
    let nothing = Drawing::new(Rect::EVERYWHERE);
    a.digest == b.digest
        || matches!((&a.drawing, &b.drawing), (Some(a), Some(b)) if same_within(a, b, NEAR_EM))
        || matches!((&a.shape, &b.shape), (Some(a), Some(b))
            if (Drawings { near: NEAR_EM, ..still(&nothing) }).same_shape(a, b))
}

fn all_same<T>(
    mut a: impl Iterator<Item = T>,
    mut b: impl Iterator<Item = T>,
    same: impl Fn(T, T) -> bool,
) -> bool {
    loop {
        match (a.next(), b.next()) {
            (Some(a), Some(b)) => {
                if !same(a, b) {
                    return false;
                }
            }
            (None, None) => return true,
            _ => return false,
        }
    }
}

/// Whether no two elements that overlap in different colours changed their order.
fn keeps_what_lies_on_top(old: &[Seen<'_>], partners: &[usize]) -> bool {
    // The first later partner of all elements from here on: an element is passed by a later one
    // only when one of these is smaller.
    let mut least = usize::MAX;
    let mut leasts: Vec<usize> = partners
        .iter()
        .rev()
        .map(|partner| {
            least = least.min(*partner);
            least
        })
        .collect();
    leasts.reverse();
    old.iter().enumerate().all(|(i, one)| {
        leasts[i] == partners[i]
            || old.iter().zip(partners).skip(i + 1).all(|(other, partner)| {
                *partner > partners[i]
                    || one.element.paint == other.element.paint && one.element.paint.is_some()
                    || !overlap(&one.area, &other.area)
            })
    })
}

/// Boxes that only touch do not hide anything of each other.
fn overlap(a: &Rect, b: &Rect) -> bool {
    a.intersection(b).is_some_and(|both| both.width() > NEAR && both.height() > NEAR)
}

#[cfg(test)]
mod tests {
    use super::{same, same_outline, seen};
    use difftych_model::{
        Blend, Color, Content, Digest, Drawing, Element, FillRule, Mode, Outline, Paint, Point, Rect,
        Segment, Shape,
    };

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    fn bar(left: f32, color: [u8; 4]) -> Element {
        let ink = Rect::new(left, 10.0, left + 20.0, 30.0);
        let [a, b, c, d] = ink.corners();
        let shape = Shape(vec![
            Segment::Move(a),
            Segment::Line(b),
            Segment::Line(c),
            Segment::Line(d),
            Segment::Close,
        ]);
        Element {
            content: Content::Path { shape, mode: Mode::Fill(FillRule::NonZero) },
            paint: Some(Paint::Color(Color(color))),
            blend: Blend::Normal,
            mask: None,
            ink,
            clip: None,
            group: None,
        }
    }

    fn drawing(elements: Vec<Element>) -> Drawing {
        Drawing { elements, ..Drawing::new(Rect::new(0.0, 0.0, 200.0, 100.0)) }
    }

    #[test]
    fn rounding_is_no_difference_and_a_tenth_of_a_pt_is_one() {
        let at = |left| drawing(vec![bar(left, RED)]);
        assert!(same(&at(50.0), &at(50.015)));
        assert!(!same(&at(50.0), &at(50.1)));
        assert!(!same(&at(50.0), &drawing(vec![bar(50.0, [254, 0, 0, 255])])));
        assert!(!same(&at(50.0), &drawing(vec![])));
    }

    #[test]
    fn letters_are_the_same_up_to_a_thousandth_of_an_em() {
        let letter = |right: f32| {
            let points = [(87.0, 0.0), (right, 0.0), (right, 715.0)].map(|(x, y)| Point::new(x, y));
            let shape = Some(Shape(points.map(Segment::Line).to_vec()));
            Outline { digest: Digest(right as u128), ink: None, font: None, shape, drawing: None }
        };
        assert!(same_outline(&letter(184.0), &letter(183.0)));
        assert!(!same_outline(&letter(184.0), &letter(182.0)));
    }

    #[test]
    fn the_order_of_drawing_counts_only_where_it_shows() {
        let two = |a: (f32, [u8; 4]), b: (f32, [u8; 4])| {
            (drawing(vec![bar(a.0, a.1), bar(b.0, b.1)]), drawing(vec![bar(b.0, b.1), bar(a.0, a.1)]))
        };
        let same_turned = |a, b| {
            let (one, other) = two(a, b);
            same(&one, &other)
        };
        assert!(same_turned((10.0, RED), (50.0, BLUE)), "apart");
        assert!(same_turned((10.0, RED), (30.0, BLUE)), "side by side");
        assert!(same_turned((10.0, RED), (20.0, RED)), "in one colour");
        assert!(!same_turned((10.0, RED), (20.0, BLUE)), "one covers the other");
    }

    #[test]
    fn what_cannot_be_seen_does_not_count() {
        let mut page = drawing(vec![bar(10.0, RED), bar(300.0, BLUE), bar(40.0, [0, 0, 0, 0])]);
        assert!(same(&page, &drawing(vec![bar(10.0, RED)])));
        let window = Rect::new(0.0, 0.0, 15.0, 100.0);
        let shape = Shape(window.corners().map(Segment::Line).to_vec());
        page.clips.clear();
        let clip = page.push_clip(shape, FillRule::NonZero, window, None);
        page.elements[0].clip = Some(clip);
        assert!(!same(&page, &drawing(vec![bar(10.0, RED)])), "half of it is cut off");
        assert_eq!(seen(&page).map(|seen| seen.area.right).collect::<Vec<_>>(), [15.0]);
    }
}
