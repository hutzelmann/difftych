//! Whether two drawings look the same to a reader: the same things at the same places, whatever
//! order they are painted in, unless that shows.

use std::collections::HashMap;

use difftych_model::{
    Clip, Color, Content, Drawing, Element, Glyph, Group, Image, Mask, Mode, Outline, Paint, Point, Rect,
    Segment, Shape, Stroke, Tiling,
};

/// Places that differ by less are the same, in pt. Rounding moves each side by up to 0.015.
const NEAR: f32 = 0.03;
/// The same for numbers that are multiplied with a size, such as those of a matrix: over 100 pt
/// they make 0.03 pt.
const NEAR_FACTOR: f32 = 0.0003;
/// The same for the drawings of Type 3 glyphs, in thousandths of an em.
const NEAR_EM: f32 = 1.0;

/// An element with the part of its box that can be seen.
#[derive(Clone, Copy)]
pub struct Seen<'a> {
    pub element: &'a Element,
    pub area: Rect,
}

/// What a reader can see of a drawing: nothing invisible, clipped away, fully transparent or
/// without ink.
pub fn seen(drawing: &Drawing) -> impl Iterator<Item = Seen<'_>> {
    drawing.elements.iter().filter_map(|element| {
        let inked = match &element.content {
            Content::Glyph(glyph) => glyph.outline.ink.is_some() || glyph.outline.drawing.is_some(),
            _ => true,
        };
        let clear = matches!(element.paint, Some(Paint::Color(Color([_, _, _, 0]))));
        let area = drawing.visible(element).filter(|_| inked && !clear)?;
        Some(Seen { element, area })
    })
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
    let sides = Drawings { before, after, near };
    if old.iter().zip(&new).all(|(old, new)| sides.same_element(old, new)) {
        return true;
    }
    sides.partners(&old, &new).is_some_and(|partners| keeps_what_lies_on_top(&old, &partners))
}

struct Drawings<'a> {
    before: &'a Drawing,
    after: &'a Drawing,
    near: f32,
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
            && a.blend == b.blend
            && self.same_content(&a.content, &b.content)
            && self.same_paint(a.paint.as_ref(), b.paint.as_ref())
            && self.same_mask(a.mask.as_deref(), b.mask.as_deref())
            && all_same(self.before.cutting(a), self.after.cutting(b), |a, b| self.same_clip(a, b))
            && all_same(self.before.groups_of(a), self.after.groups_of(b), |a, b| self.same_group(a, b))
    }

    fn same_content(&self, a: &Content, b: &Content) -> bool {
        match (a, b) {
            (Content::Glyph(a), Content::Glyph(b)) => self.same_glyph(a, b),
            (Content::Path { shape: a, mode: x }, Content::Path { shape: b, mode: y }) => {
                self.same_mode(x, y) && self.same_shape(a, b)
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
            && same_matrix(&a.pen, &b.pen, self.near)
            && same_dashes
            && (a.dashes.is_empty() || self.same_length(a.dash_offset, b.dash_offset))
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
            && self.same_point(a.origin, b.origin)
            && same_within(&a.cell, &b.cell, self.near)
    }

    fn same_mask(&self, a: Option<&Mask>, b: Option<&Mask>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => {
                (a.kind, a.background, a.transfer) == (b.kind, b.background, b.transfer)
                    && same_within(&a.drawing, &b.drawing, self.near)
            }
            (None, None) => true,
            _ => false,
        }
    }

    fn same_clip(&self, a: &Clip, b: &Clip) -> bool {
        a.rule == b.rule && self.same_shape(&a.shape, &b.shape)
    }

    fn same_group(&self, a: &Group, b: &Group) -> bool {
        (a.opacity, a.blend, a.isolated, a.knockout) == (b.opacity, b.blend, b.isolated, b.knockout)
            && self.same_mask(a.mask.as_deref(), b.mask.as_deref())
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
        self.same_length(a.x, b.x) && self.same_length(a.y, b.y)
    }

    fn same_length(&self, a: f32, b: f32) -> bool {
        (a - b).abs() <= self.near
    }
}

fn same_matrix(a: &[f32; 4], b: &[f32; 4], near: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= near)
}

/// Digests of Type 3 glyphs may differ by rounding alone; then their drawings tell.
fn same_outline(a: &Outline, b: &Outline) -> bool {
    a.digest == b.digest
        || matches!((&a.drawing, &b.drawing), (Some(a), Some(b)) if same_within(a, b, NEAR_EM))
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
    use super::{same, seen};
    use difftych_model::{
        Blend, Color, Content, Drawing, Element, FillRule, Mode, Paint, Rect, Segment, Shape,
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
