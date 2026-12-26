//! Lines and curves.

use crate::{Point, Rect};

/// One step of a drawn line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    Move(Point),
    Line(Point),
    /// A curve with one control point, then its end.
    Quad(Point, Point),
    /// A curve with two control points, then its end.
    Cubic(Point, Point, Point),
    Close,
}

/// What counts as inside where a line crosses itself or one shape lies in another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillRule {
    NonZero,
    EvenOdd,
}

/// Lines and curves, one after another.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shape(pub Vec<Segment>);

/// Straight pieces that stand for a curve. A quarter circle of 10 pt is then off by 0.01 pt.
const PIECES: usize = 16;
/// Two places closer than this are one: positions differ by as much between equal builds.
const NEAR: f32 = 0.015;
/// Shapes with more pairs of edges are not compared edge by edge.
const MOST_EDGES: usize = 4_000_000;

impl Shape {
    /// The upright rectangle this shape is, if it is one.
    pub fn as_rect(&self) -> Option<Rect> {
        let mut corners = Vec::with_capacity(5);
        for (i, segment) in self.0.iter().enumerate() {
            match segment {
                Segment::Move(point) if i == 0 => corners.push(*point),
                Segment::Line(point) => corners.push(*point),
                Segment::Close if i + 1 == self.0.len() => {}
                _ => return None,
            }
        }
        let near = |a: f32, b: f32| (a - b).abs() <= NEAR;
        if corners.len() == 5 && near(corners[0].x, corners[4].x) && near(corners[0].y, corners[4].y) {
            corners.pop();
        }
        let [a, b, c, d] = corners[..] else { return None };
        let upright = |a: Point, b: Point, c: Point, d: Point| {
            near(a.x, b.x) && near(b.y, c.y) && near(c.x, d.x) && near(d.y, a.y)
        };
        (upright(a, b, c, d) || upright(b, c, d, a)).then(|| Rect::around([a, c])).flatten()
    }

    /// The box around the part of the outline that lies in `rect`.
    pub fn bounds_in(&self, rect: &Rect) -> Option<Rect> {
        let parts = self.edges().into_iter().filter_map(|(from, to)| part_in(from, to, rect));
        Rect::around(parts.flat_map(|(from, to)| [from, to]))
    }

    /// Whether the whole of `rect` is inside, so that this shape as a clip leaves it alone.
    pub fn contains(&self, rule: FillRule, rect: &Rect) -> bool {
        if let Some(own) = self.as_rect() {
            return own.contains(rect, NEAR);
        }
        // A little smaller, so that touching the edge does not count as crossing it.
        let by = NEAR.min(rect.width() / 2.0);
        let down = NEAR.min(rect.height() / 2.0);
        let inner = Rect::new(rect.left + by, rect.top + down, rect.right - by, rect.bottom - down);
        let edges = self.edges();
        if edges.iter().any(|(from, to)| crosses(*from, *to, &inner)) {
            return false;
        }
        let turns = turns(&edges, Point::new(inner.left, inner.top));
        match rule {
            FillRule::NonZero => turns != 0,
            FillRule::EvenOdd => turns % 2 != 0,
        }
    }

    /// Whether this shape, `by` further on, has the same outline as another one that is written down
    /// in another way: with other curves or more points. An open part counts as closed.
    pub fn runs_along(&self, other: &Self, by: Point, near: f32) -> bool {
        let moved = |point: Point| Point::new(point.x + by.x, point.y + by.y);
        let a: Vec<_> = self.edges().into_iter().map(|(from, to)| (moved(from), moved(to))).collect();
        let b = other.edges();
        !a.is_empty()
            && !b.is_empty()
            && a.len() * b.len() <= MOST_EDGES
            && follows(&a, &b, near)
            && follows(&b, &a, near)
    }

    /// Whether the part of this outline in the first box is the part of the other outline in the second
    /// one, after `carry` took it there. `back` is the way back.
    pub fn runs_along_in(
        &self,
        other: &Self,
        [here, there]: [&Rect; 2],
        [carry, back]: [&dyn Fn(Point) -> Point; 2],
        near: f32,
    ) -> bool {
        let (a, b) = (self.edges(), other.edges());
        let inside = |edges: &[(Point, Point)], rect: &Rect, way: &dyn Fn(Point) -> Point| -> Vec<_> {
            let parts = edges.iter().filter_map(|(from, to)| part_in(*from, *to, rect));
            parts.flat_map(|(from, to)| [(way(from), way(from)), (way(from), way(to))]).collect()
        };
        let (old, new) = (inside(&a, here, carry), inside(&b, there, back));
        old.len().max(new.len()) * a.len().max(b.len()) <= MOST_EDGES
            && follows(&old, &b, near)
            && follows(&new, &a, near)
    }

    /// Straight edges, with every part closed.
    fn edges(&self) -> Vec<(Point, Point)> {
        let mut edges = Vec::new();
        let (mut start, mut at) = (Point::default(), Point::default());
        for segment in &self.0 {
            match *segment {
                Segment::Move(to) => {
                    edges.push((at, start));
                    (start, at) = (to, to);
                }
                Segment::Line(to) => {
                    edges.push((at, to));
                    at = to;
                }
                Segment::Quad(control, to) => {
                    let (from, third) = (at, |a: f32, b: f32| a + (b - a) * 2.0 / 3.0);
                    let near = |end: Point| Point::new(third(end.x, control.x), third(end.y, control.y));
                    curve(&mut edges, [from, near(from), near(to), to]);
                    at = to;
                }
                Segment::Cubic(first, second, to) => {
                    curve(&mut edges, [at, first, second, to]);
                    at = to;
                }
                Segment::Close => {
                    edges.push((at, start));
                    at = start;
                }
            }
        }
        edges.push((at, start));
        edges.retain(|(from, to)| from != to);
        edges
    }
}

/// Whether every edge ends on another one.
fn follows(edges: &[(Point, Point)], others: &[(Point, Point)], near: f32) -> bool {
    let on = |point: Point, (from, to): &(Point, Point)| {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let along = ((point.x - from.x) * dx + (point.y - from.y) * dy) / (dx * dx + dy * dy);
        let along = along.clamp(0.0, 1.0);
        (from.x + along * dx - point.x).hypot(from.y + along * dy - point.y) <= near
    };
    edges.iter().all(|(_, to)| others.iter().any(|other| on(*to, other)))
}

fn curve(edges: &mut Vec<(Point, Point)>, [a, b, c, d]: [Point; 4]) {
    let mut from = a;
    for i in 1..=PIECES {
        let t = i as f32 / PIECES as f32;
        let s = 1.0 - t;
        let weights = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
        let mix = |values: [f32; 4]| values.iter().zip(weights).map(|(value, weight)| value * weight).sum();
        let to =
            if i == PIECES { d } else { Point::new(mix([a.x, b.x, c.x, d.x]), mix([a.y, b.y, c.y, d.y])) };
        edges.push((from, to));
        from = to;
    }
}

/// Whether the straight line touches the box.
fn crosses(from: Point, to: Point, rect: &Rect) -> bool {
    part_in(from, to, rect).is_some()
}

/// The part of a straight line in a box: it is cut to the box side by side (Liang and Barsky).
fn part_in(from: Point, to: Point, rect: &Rect) -> Option<(Point, Point)> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let (mut enter, mut leave) = (0f32, 1f32);
    for (step, room) in [
        (-dx, from.x - rect.left),
        (dx, rect.right - from.x),
        (-dy, from.y - rect.top),
        (dy, rect.bottom - from.y),
    ] {
        if step == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if step < 0.0 {
            enter = enter.max(room / step);
        } else {
            leave = leave.min(room / step);
        }
    }
    let at = |share: f32| Point::new(from.x + share * dx, from.y + share * dy);
    (enter <= leave).then(|| (at(enter), at(leave)))
}

/// How often the edges run around the point.
fn turns(edges: &[(Point, Point)], point: Point) -> i32 {
    edges
        .iter()
        .map(|(from, to)| {
            let side = (to.x - from.x) * (point.y - from.y) - (point.x - from.x) * (to.y - from.y);
            if from.y <= point.y && to.y > point.y && side > 0.0 {
                1
            } else if from.y > point.y && to.y <= point.y && side < 0.0 {
                -1
            } else {
                0
            }
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::{FillRule, Segment, Shape};
    use crate::{Point, Rect};

    fn polygon(points: &[(f32, f32)]) -> Vec<Segment> {
        let mut segments: Vec<_> = points.iter().map(|(x, y)| Segment::Line(Point::new(*x, *y))).collect();
        segments[0] = Segment::Move(Point::new(points[0].0, points[0].1));
        segments.push(Segment::Close);
        segments
    }

    /// A box from 0 to 100 with corners rounded by 20.
    fn rounded() -> Shape {
        let at = Point::new;
        let bend = 9.0;
        Shape(vec![
            Segment::Move(at(20.0, 0.0)),
            Segment::Line(at(80.0, 0.0)),
            Segment::Cubic(at(100.0 - bend, 0.0), at(100.0, bend), at(100.0, 20.0)),
            Segment::Line(at(100.0, 80.0)),
            Segment::Quad(at(100.0, 100.0), at(80.0, 100.0)),
            Segment::Line(at(20.0, 100.0)),
            Segment::Cubic(at(bend, 100.0), at(0.0, 100.0 - bend), at(0.0, 80.0)),
            Segment::Line(at(0.0, 20.0)),
            Segment::Cubic(at(0.0, bend), at(bend, 0.0), at(20.0, 0.0)),
        ])
    }

    #[test]
    fn a_rectangle_is_known_from_any_corner_and_in_both_directions() {
        let rect = Some(Rect::new(1.0, 2.0, 5.0, 9.0));
        for points in [
            [(1.0, 2.0), (5.0, 2.0), (5.0, 9.0), (1.0, 9.0)],
            [(5.0, 9.0), (5.0, 2.0), (1.0, 2.0), (1.0, 9.0)],
        ] {
            assert_eq!(Shape(polygon(&points)).as_rect(), rect);
        }
        assert_eq!(Shape(polygon(&[(1.0, 2.0), (5.0, 3.0), (5.0, 9.0), (1.0, 9.0)])).as_rect(), None);
        assert_eq!(rounded().as_rect(), None);
    }

    #[test]
    fn a_rounded_box_contains_text_in_its_middle_but_not_in_its_corner() {
        let inside = |rect| rounded().contains(FillRule::NonZero, &rect);
        assert!(inside(Rect::new(10.0, 40.0, 90.0, 60.0)));
        assert!(inside(Rect::new(0.0, 40.0, 100.0, 60.0)), "touching the edge is inside");
        assert!(!inside(Rect::new(1.0, 1.0, 50.0, 50.0)), "the corner is cut off");
        assert!(!inside(Rect::new(-5.0, 40.0, 90.0, 60.0)), "sticks out");
        assert!(!inside(Rect::new(200.0, 40.0, 210.0, 60.0)), "lies outside");
        assert!(!inside(Rect::new(-5.0, -5.0, 105.0, 105.0)), "lies around it");
        assert!(inside(Rect::new(30.0, 50.0, 60.0, 50.0)), "a line without a height");
    }

    #[test]
    fn outlines_are_compared_in_a_box_alone() {
        let mut taller = rounded();
        for segment in &mut taller.0[3..7] {
            match segment {
                Segment::Line(a) => a.y += 30.0,
                Segment::Quad(a, b) => (a.y, b.y) = (a.y + 30.0, b.y + 30.0),
                Segment::Cubic(a, b, c) => (a.y, b.y, c.y) = (a.y + 30.0, b.y + 30.0, c.y + 30.0),
                _ => {}
            }
        }
        let stays = |at: Point| at;
        let same_in = |rect: Rect| {
            rounded().runs_along_in(&taller, [&rect, &rect], [&stays, &stays], 0.1)
                && taller.runs_along_in(&rounded(), [&rect, &rect], [&stays, &stays], 0.1)
        };
        assert!(same_in(Rect::new(0.0, 0.0, 100.0, 30.0)), "the upper corners are the same");
        assert!(!same_in(Rect::new(0.0, 60.0, 100.0, 100.0)), "the lower ones are not");
        assert!(!same_in(Rect::new(40.0, 60.0, 60.0, 110.0)), "an edge that only one of them has there");
    }

    #[test]
    fn a_hole_counts_by_the_fill_rule() {
        let mut segments = polygon(&[(0.0, 0.0), (90.0, 0.0), (90.0, 90.0), (0.0, 90.0)]);
        segments.extend(polygon(&[(30.0, 30.0), (60.0, 30.0), (60.0, 60.0), (30.0, 60.0)]));
        let shape = Shape(segments);
        let hole = Rect::new(40.0, 40.0, 50.0, 50.0);
        assert!(shape.contains(FillRule::NonZero, &hole));
        assert!(!shape.contains(FillRule::EvenOdd, &hole));
        assert!(shape.contains(FillRule::EvenOdd, &Rect::new(5.0, 5.0, 25.0, 80.0)));
    }
}
