//! Things that lie on each other and changed which one is on top.

use std::collections::HashSet;

use difftych_model::{Content, Drawing, Element, Mode, Rect};

use super::links::Links;

/// Pages with more pairs of a drawing and another thing are not looked at.
const MOST: usize = 4_000_000;
/// The box of a thin line is the line itself, in pt.
const THIN: f32 = 3.0;
/// So much must two things share before one can hide the other, in pt.
const SHARED: f32 = 0.1;

/// Pairs of an earlier and a later item that look the same but came to lie above or below another
/// thing. Of two such things the smaller one is named. `loose` are drawings that may lie above or below
/// a word as it comes.
pub fn turned(links: &Links<'_, '_>, (i, j): (usize, usize), loose: &HashSet<usize>) -> Vec<(usize, usize)> {
    let (before, after) = (links.sides.before, links.sides.after);
    let stayed: Vec<(usize, usize)> = before
        .on(i)
        .filter_map(|item| links.before()[item].map(|link| (item, link.item)))
        .filter(|(_, item)| after.items[*item].page == j)
        .collect();
    let drawn: Vec<(usize, usize)> =
        stayed.iter().copied().filter(|(item, _)| !before.items[*item].is_word()).collect();
    if stayed.len() * drawn.len() > MOST {
        return Vec::new();
    }
    // The drawings are asked again and again, so their places in the order of painting are kept.
    let span = |(a, b): &(usize, usize)| [range(&before.indices(*a)), range(&after.indices(*b))];
    let spans: Vec<_> = stayed.iter().map(span).collect();
    let mut found = Vec::new();
    for one in &drawn {
        let [old, new] = span(one);
        for (other, [other_old, other_new]) in stayed.iter().zip(&spans) {
            let changed =
                old.1 < other_old.0 && other_new.1 < new.0 || other_old.1 < old.0 && new.1 < other_new.0;
            if !changed || loose.contains(&one.0) && before.items[other.0].is_word() {
                continue;
            }
            let (pages, areas) = (
                [&before.page(one.0).drawing, &after.page(one.1).drawing],
                [
                    [before.items[one.0].area, before.items[other.0].area],
                    [after.items[one.1].area, after.items[other.1].area],
                ],
            );
            let elements = [before.elements(one.0), before.elements(other.0)];
            let shows = areas.iter().all(|[a, b]| shared(a, b).is_some())
                && !one_color(&elements)
                && (hides(pages[0], &elements[0], &areas[0]) || {
                    let [a, b] = areas[0];
                    hides(pages[0], &elements[1], &[b, a])
                });
            if shows {
                let size = |area: &Rect| area.width() * area.height();
                found.push(if size(&areas[0][0]) < size(&areas[0][1]) { *one } else { *other });
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// The first and the last place in the order of painting.
fn range(indices: &[usize]) -> (usize, usize) {
    let first = indices.iter().min().copied().unwrap_or(0);
    (first, indices.iter().max().copied().unwrap_or(first))
}

fn shared(a: &Rect, b: &Rect) -> Option<Rect> {
    a.intersection(b).filter(|both| both.width() > SHARED && both.height() > SHARED)
}

fn one_color(elements: &[Vec<&Element>; 2]) -> bool {
    let mut paints = elements.iter().flatten().map(|element| &element.paint);
    let first = paints.next();
    first.is_some_and(|first| first.is_some() && paints.all(|paint| paint == first))
}

/// Whether a drawing covers what it shares with another thing, not only by its box.
fn hides(page: &Drawing, elements: &[&Element], [area, other]: &[Rect; 2]) -> bool {
    let Some(both) = shared(area, other) else { return false };
    elements.iter().any(|element| match &element.content {
        Content::Image(_) => true,
        Content::Path { shape, mode: Mode::Fill(rule) } => {
            shape.as_rect().is_some() || shape.contains(*rule, &both)
        }
        Content::Path { mode: Mode::Stroke(_), .. } => {
            page.visible(element).is_some_and(|line| line.width().min(line.height()) <= THIN)
        }
        Content::Glyph(_) | Content::Path { mode: Mode::Invisible, .. } => false,
    })
}
