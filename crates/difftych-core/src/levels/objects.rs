//! Drawings: which painted shapes are one thing, and which of them look the same.

use std::collections::HashMap;

use difftych_model::{Blend, Color, Content, Drawing, Element, Mode, Paint, Point, Rect, Segment, Shape};

use crate::look;

/// A frame of four lines: so thick is a line at most, and so well do they meet, in pt.
const THIN: f32 = 3.0;
const MEET: f32 = 1.0;
/// The lines of a frame are drawn shortly after one another.
const TOGETHER: usize = 8;

/// Something drawn beside the text.
#[derive(Debug, Clone)]
pub struct Object {
    /// Indices into the elements of the page.
    pub elements: Vec<usize>,
    /// The box around it, before and after clips.
    pub ink: Rect,
    pub area: Rect,
    /// Whether it is a frame made of four lines.
    pub is_frame: bool,
}

/// What is drawn on a page.
pub struct Drawn {
    pub objects: Vec<Object>,
    /// The paints that cover all of it.
    pub grounds: Vec<Paint>,
    /// Boxes that would be frames, but are tables or cells of them.
    pub tables: Vec<Rect>,
}

/// The drawings of a page that can be seen.
pub fn objects(drawing: &Drawing) -> Drawn {
    let mut ground = Ground { paint: Color([255; 4]), above: Vec::new(), all: Vec::new() };
    let mut found: Vec<Object> = Vec::new();
    for (index, element) in drawing.elements.iter().enumerate() {
        let Some(area) = look::area(drawing, element) else { continue };
        if matches!(element.content, Content::Glyph(_)) {
            ground.above.push(area);
            continue;
        }
        if ground.takes(drawing, element, &area) {
            continue;
        }
        ground.above.push(area);
        let twin = found.last_mut().filter(|last| {
            last.elements.last().is_some_and(|last| is_twin(&drawing.elements[*last], element))
        });
        match twin {
            Some(last) => {
                last.elements.push(index);
                last.ink = last.ink.union(&element.ink);
                last.area = last.area.union(&area);
            }
            None => found.push(Object { elements: vec![index], ink: element.ink, area, is_frame: false }),
        }
    }
    let (objects, tables) = frames(drawing, found);
    Drawn { objects, grounds: ground.all, tables }
}

/// What lies below all else.
struct Ground {
    paint: Color,
    /// What was painted on it so far.
    above: Vec<Rect>,
    all: Vec<Paint>,
}

impl Ground {
    /// Whether an element is the ground itself or cannot be told from it.
    fn takes(&mut self, drawing: &Drawing, element: &Element, area: &Rect) -> bool {
        let Content::Path { shape, mode: Mode::Fill(rule) } = &element.content else { return false };
        let covers = shape.as_rect().is_some_and(|rect| rect.contains(&drawing.frame, 1.0))
            || shape.contains(*rule, &drawing.frame);
        let plain = element.blend == Blend::Normal && element.mask.is_none() && element.group.is_none();
        let color = match &element.paint {
            Some(Paint::Color(color)) if plain && color.0[3] == 255 => Some(*color),
            _ => None,
        };
        if covers && area.contains(&drawing.frame, 1.0) {
            if let Some(color) = color {
                // It hides all there was.
                (self.paint, self.above, self.all) = (color, Vec::new(), Vec::new());
            }
            if color != Some(Color([255; 4])) {
                self.all.extend(element.paint.clone());
            }
            return true;
        }
        color == Some(self.paint) && !self.above.iter().any(|below| overlap(below, area))
    }
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.intersection(b)
        .is_some_and(|both| both.width().min(both.height()) > 0.05 || a.width().min(a.height()) < 0.1)
}

/// One shape painted twice, inside and along its edge. A fill needs no closing segment.
fn is_twin(a: &Element, b: &Element) -> bool {
    let open = |shape: &'_ Shape| shape.0.strip_suffix(&[Segment::Close]).unwrap_or(&shape.0).to_vec();
    match (&a.content, &b.content) {
        (Content::Path { shape: a, mode: x }, Content::Path { shape: b, mode: y }) => {
            matches!((x, y), (Mode::Fill(_), Mode::Stroke(_)) | (Mode::Stroke(_), Mode::Fill(_)))
                && open(a) == open(b)
        }
        _ => false,
    }
}

/// Makes one object of four thin lines that meet at their ends, as LaTeX draws a frame. The cells of a
/// table have such lines too, but they go on in those of the next cell, and a table as a whole has lines
/// from edge to edge in it.
fn frames(drawing: &Drawing, objects: Vec<Object>) -> (Vec<Object>, Vec<Rect>) {
    let mut taken = vec![false; objects.len()];
    let (mut found, mut tables) = (Vec::new(), Vec::new());
    for i in 0..objects.len() {
        if taken[i] {
            continue;
        }
        let Some(four) = frame_from(drawing, &objects, &taken, i) else { continue };
        let parts = || four.iter().map(|part| &objects[*part]);
        let union = |a: Rect, b: Rect| a.union(&b);
        if goes_on(drawing, &objects, &four) || is_divided(drawing, &objects, &four) {
            tables.extend(parts().map(|part| part.area).reduce(union));
            continue;
        }
        four.iter().for_each(|part| taken[*part] = true);
        found.push((
            i,
            Object {
                elements: parts().flat_map(|part| part.elements.clone()).collect(),
                ink: parts().map(|part| part.ink).reduce(union).unwrap_or_default(),
                area: parts().map(|part| part.area).reduce(union).unwrap_or_default(),
                is_frame: true,
            },
        ));
    }
    let single = objects.into_iter().enumerate().zip(&taken).filter(|(_, taken)| !**taken);
    found.extend(single.map(|(object, _)| object));
    found.sort_by_key(|(index, _)| *index);
    (found.into_iter().map(|(_, object)| object).collect(), tables)
}

/// Whether a line of a frame goes on beyond the corner. `four` are its top, bottom, left and right line.
fn goes_on(drawing: &Drawing, objects: &[Object], four: &[usize; 4]) -> bool {
    let paint = |object: &Object| &drawing.elements[object.elements[0]].paint;
    let near = |a: f32, b: f32, slack: f32| (a - b).abs() <= slack;
    let follows = |line: &Rect, other: &Rect, is_level: bool| {
        let slack = MEET + line.width().min(line.height());
        if is_level {
            near(line.top, other.top, MEET)
                && near(line.bottom, other.bottom, MEET)
                && (near(line.right, other.left, slack) || near(line.left, other.right, slack))
        } else {
            near(line.left, other.left, MEET)
                && near(line.right, other.right, MEET)
                && (near(line.bottom, other.top, slack) || near(line.top, other.bottom, slack))
        }
    };
    let others = objects.iter().enumerate().filter(|(i, _)| !four.contains(i));
    others.filter(|(_, other)| paint(other) == paint(&objects[four[0]])).any(|(_, other)| {
        four.iter().enumerate().any(|(n, line)| follows(&objects[*line].ink, &other.ink, n < 2))
    })
}

/// Whether another line goes through a frame from edge to edge, as between the rows and columns of a
/// small table. `four` are its top, bottom, left and right line.
fn is_divided(drawing: &Drawing, objects: &[Object], four: &[usize; 4]) -> bool {
    let paint = |object: &Object| &drawing.elements[object.elements[0]].paint;
    let [top, bottom, left, right] = four.map(|i| objects[i].ink);
    let near = |a: f32, b: f32| (a - b).abs() <= MEET + THIN;
    let is_within = |at: f32, from: f32, to: f32| from + THIN < at && at < to - THIN;
    let divides = |line: &Rect| {
        let across = line.height() <= THIN
            && near(line.left, left.left)
            && near(line.right, right.right)
            && is_within(line.middle().y, top.bottom, bottom.top);
        let down = line.width() <= THIN
            && near(line.top, top.top)
            && near(line.bottom, bottom.bottom)
            && is_within(line.middle().x, left.right, right.left);
        across || down
    };
    let mut others = objects.iter().enumerate().filter(|(i, _)| !four.contains(i));
    others.any(|(_, other)| divides(&other.ink) && paint(other) == paint(&objects[four[0]]))
}

/// The top, bottom, left and right line of a frame whose first line is `first`.
fn frame_from(drawing: &Drawing, objects: &[Object], taken: &[bool], first: usize) -> Option<[usize; 4]> {
    let paint = &drawing.elements[objects[first].elements[0]].paint;
    let fits = |i: &usize| {
        let object = &objects[*i];
        let [element] = object.elements[..] else { return false };
        let ink = object.ink;
        !taken[*i]
            && drawing.elements[element].paint == *paint
            && ink.width().min(ink.height()) <= THIN
            && ink.width().max(ink.height()) > 2.0 * THIN
    };
    let lines: Vec<usize> = (first..objects.len().min(first + TOGETHER)).filter(fits).collect();
    if lines.first() != Some(&first) {
        return None;
    }
    let near = |a: f32, b: f32| (a - b).abs() <= MEET + THIN;
    let ink = |i: usize| objects[i].ink;
    let level = |i: &usize| ink(*i).width() > ink(*i).height();
    let (flat, upright): (Vec<usize>, Vec<usize>) = lines.iter().partition(|i| level(i));
    for (n, top) in flat.iter().enumerate() {
        for bottom in &flat[n + 1..] {
            let (a, b) = if ink(*top).top <= ink(*bottom).top {
                (ink(*top), ink(*bottom))
            } else {
                (ink(*bottom), ink(*top))
            };
            if (a.left - b.left).abs() > MEET
                || (a.right - b.right).abs() > MEET
                || b.top - a.top < 2.0 * THIN
            {
                continue;
            }
            let side = |x: fn(&Rect) -> f32| {
                upright.iter().copied().find(|i| {
                    let line = ink(*i);
                    near(x(&line), x(&a)) && near(line.top, a.top) && near(line.bottom, b.bottom)
                })
            };
            if let (Some(left), Some(right)) = (side(|line| line.left), side(|line| line.right))
                && left != right
            {
                let four = [*top, *bottom, left, right];
                return four.contains(&first).then_some(four);
            }
        }
    }
    None
}

/// Numbers for drawings: equal ones look the same, wherever they stand.
#[derive(Default)]
pub struct Shapes<'a> {
    /// Examples of each look, by what is quickly compared.
    known: HashMap<Rough, Vec<Known<'a>>>,
    next: u32,
}

/// Kinds of the parts, their colours and the size in whole pt.
type Rough = (Vec<(u8, usize, [u8; 4])>, i32, i32);

struct Known<'a> {
    drawing: &'a Drawing,
    elements: Vec<usize>,
    ink: Rect,
    key: u32,
}

/// Words and drawings have different numbers.
const FIRST: u32 = 1 << 31;

impl<'a> Shapes<'a> {
    pub fn key(&mut self, drawing: &'a Drawing, object: &Object) -> u32 {
        let rough = rough(drawing, object);
        for (wide, high) in (-1..=1).flat_map(|wide| (-1..=1).map(move |high| (wide, high))) {
            let near = (rough.0.clone(), rough.1 + wide, rough.2 + high);
            let known = self.known.get(&near).into_iter().flatten().find(|known| known.fits(drawing, object));
            if let Some(known) = known {
                return known.key;
            }
        }
        let key = FIRST + self.next;
        self.next += 1;
        let known = Known { drawing, elements: object.elements.clone(), ink: object.ink, key };
        self.known.entry(rough).or_default().push(known);
        key
    }
}

impl Known<'_> {
    fn fits(&self, drawing: &Drawing, object: &Object) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 0.1;
        near(self.ink.width(), object.ink.width())
            && near(self.ink.height(), object.ink.height())
            && look_same((self.drawing, &self.elements, &self.ink), (drawing, &object.elements, &object.ink))
    }
}

fn look_same(a: (&Drawing, &[usize], &Rect), b: (&Drawing, &[usize], &Rect)) -> bool {
    let by = Point::new(b.2.left - a.2.left, b.2.top - a.2.top);
    a.1.iter().zip(b.1).all(|(i, j)| look::same_moved((a.0, &a.0.elements[*i]), (b.0, &b.0.elements[*j]), by))
}

fn rough(drawing: &Drawing, object: &Object) -> Rough {
    let parts = object.elements.iter().map(|index| {
        let element = &drawing.elements[*index];
        let color = match &element.paint {
            Some(Paint::Color(color)) => color.0,
            _ => [1, 2, 3, 0],
        };
        match &element.content {
            Content::Path { shape, mode } => {
                let is_box = usize::from(shape.as_rect().is_some());
                (u8::from(matches!(mode, Mode::Fill(_))), is_box, color)
            }
            Content::Image(image) => (2, image.digest.0 as usize, color),
            Content::Glyph(_) => (3, 0, color),
        }
    });
    (parts.collect(), object.ink.width().floor() as i32, object.ink.height().floor() as i32)
}
