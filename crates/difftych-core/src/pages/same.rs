//! Pages that hold the same at the same places, apart from headers, footers and page numbers. After
//! a rebuild on another day the digests of all pages differ; this still tells which are equal.

use std::collections::{BTreeMap, BTreeSet};

use difftych_model::{Content, Digest, Element, Hasher, Point, Rect, Segment, Word};

use super::content::Contents;
use crate::result::Sides;

/// Things within this many pt are at one place. Rounding moves them by much less.
const NEAR: f32 = 1.0;

/// The words and drawings of a page in the order in which they are drawn or read.
#[derive(Debug, Clone)]
pub struct Stands {
    /// Of all their numbers. Only pages with the same ones are compared place by place.
    things: Digest,
    places: Vec<Point>,
}

#[derive(Default)]
pub struct Builder {
    things: Hasher,
    places: Vec<Point>,
}

impl Builder {
    /// `look` is the number of the word with its letters and colours.
    pub fn word(&mut self, look: u32, word: &Word) {
        self.things.word(2 * u64::from(look));
        self.places.push(middle(&word.ink));
    }

    pub fn drawing(&mut self, drawing: u32, element: &Element, area: &Rect) {
        self.things.word(2 * u64::from(drawing) + 1);
        self.places.push(balance(element, area));
    }

    pub fn finish(self) -> Stands {
        Stands { things: self.things.finish(), places: self.places }
    }
}

impl Stands {
    fn is_like(&self, other: &Self) -> bool {
        let near = |a: &Point, b: &Point| (a.x - b.x).abs() <= NEAR && (a.y - b.y).abs() <= NEAR;
        self.things == other.things
            && self.places.len() == other.places.len()
            && self.places.iter().zip(&other.places).all(|(a, b)| near(a, b))
    }
}

fn middle(area: &Rect) -> Point {
    Point::new((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0)
}

/// The mean of the points of a line, so that an arrow to the left is not one to the right.
fn balance(element: &Element, area: &Rect) -> Point {
    let Content::Path { shape, .. } = &element.content else { return middle(area) };
    let points = shape.0.iter().filter_map(|segment| match segment {
        Segment::Move(to) | Segment::Line(to) | Segment::Quad(_, to) | Segment::Cubic(_, _, to) => Some(to),
        Segment::Close => None,
    });
    let (x, y, count) =
        points.fold((0.0, 0.0, 0.0), |(x, y, count), to| (x + to.x, y + to.y, count + 1.0f32));
    if count > 0.0 { Point::new(x / count, y / count) } else { middle(area) }
}

/// Pages that are equal, with one of them to compare others with.
struct Kind<'a> {
    first: &'a Stands,
    pages: Sides<Vec<usize>>,
}

/// Picks the pages of one document.
type Side = fn(&mut Sides<Vec<usize>>) -> &mut Vec<usize>;

/// The free pages that hold the same as one page of the other document and no further one. Which of
/// several equal pages is meant, or of several without content, only their order can tell.
pub fn only_partners<'a>(
    contents: &'a Sides<BTreeMap<usize, Contents>>,
    free: &Sides<BTreeSet<usize>>,
) -> Vec<(usize, usize)> {
    let mut kinds: BTreeMap<Digest, Vec<Kind>> = BTreeMap::new();
    let mut add = |pages: &'a BTreeMap<usize, Contents>, free: &BTreeSet<usize>, side: Side| {
        for page in free {
            let Some(held) = pages.get(page).filter(|held| !held.is_blank()) else { continue };
            let stands = &held.stands;
            let kinds = kinds.entry(stands.things).or_default();
            let at = kinds.iter().position(|kind| kind.first.is_like(stands)).unwrap_or(kinds.len());
            if at == kinds.len() {
                kinds.push(Kind { first: stands, pages: Sides::default() });
            }
            side(&mut kinds[at].pages).push(*page);
        }
    };
    add(&contents.before, &free.before, |same| &mut same.before);
    add(&contents.after, &free.after, |same| &mut same.after);
    let pairs = kinds.into_values().flatten().filter_map(|Kind { pages, .. }| {
        match (&pages.before[..], &pages.after[..]) {
            ([before], [after]) => Some((*before, *after)),
            _ => None,
        }
    });
    pairs.collect()
}

#[cfg(test)]
mod tests {
    use super::Builder;
    use difftych_model::{Blend, Content, Element, FillRule, Mode, Point, Rect, Segment, Shape};

    /// An arrowhead of 10 pt from its flat end to its tip.
    fn head(flat: f32, tip: f32) -> Element {
        let [a, b, c] = [(flat, 0.0), (tip, 5.0), (flat, 10.0)].map(|(x, y)| Point::new(x, y));
        let shape = Shape(vec![Segment::Move(a), Segment::Line(b), Segment::Line(c), Segment::Close]);
        Element {
            content: Content::Path { shape, mode: Mode::Fill(FillRule::NonZero) },
            paint: None,
            blend: Blend::Normal,
            mask: None,
            ink: Rect::new(flat.min(tip), 0.0, flat.max(tip), 10.0),
            clip: None,
            group: None,
        }
    }

    #[test]
    fn an_arrow_to_the_left_is_not_one_to_the_right() {
        let page = |element: Element| {
            let mut builder = Builder::default();
            builder.drawing(0, &element, &element.ink);
            builder.finish()
        };
        let right = page(head(20.0, 30.0));
        assert!(right.is_like(&page(head(20.01, 30.01))), "rounding");
        assert!(!right.is_like(&page(head(30.0, 20.0))));
    }
}
