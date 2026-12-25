//! The looks of glyphs, each read once for a document.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use difftych_model::{Content, Digest, Drawing, Hasher, Outline, Paint as Painted, Rect, Text};
use hayro_interpret::color::{AlphaColor, Color};
use hayro_interpret::font::{Glyph, OutlineGlyph, Type3Glyph};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::kurbo::{Affine, Shape as _};
use hayro_interpret::{CacheKey, Paint};

use crate::convert;
use crate::recorder::{Caches, Recorder};

/// hayro scales all outlines to so many units per em.
pub(crate) const UNITS: f32 = 1000.0;

#[derive(Default)]
pub(crate) struct Outlines {
    outlines: HashMap<u128, Arc<Outline>>,
    /// By glyph and by the paint it is shown in.
    drawn: HashMap<(u128, u128), Arc<Outline>>,
}

pub(crate) fn text(glyph: &Glyph<'_>) -> Text {
    match glyph.as_unicode() {
        None => Text::Unknown,
        Some(BfString::Char(char)) => Text::Char(char),
        Some(BfString::String(text)) => Text::String(text.into()),
    }
}

pub(crate) fn outline(caches: &mut Caches<'_>, glyph: &OutlineGlyph) -> Arc<Outline> {
    let new = || {
        let path = glyph.outline();
        let bounds = convert::rect(path.bounding_box());
        let name = glyph.font_data().and_then(|font| font.postscript_name);
        Arc::new(Outline {
            digest: convert::outline_digest(&path),
            ink: (!path.elements().is_empty()).then(|| in_em(bounds)),
            font: name.map(|name| without_tag(&name).into()),
            drawing: None,
        })
    };
    let key = glyph.identifier().glyph_key();
    Arc::clone(caches.outlines.outlines.entry(key).or_insert_with(new))
}

/// A glyph of a Type 3 font is a drawing. Most take the colour of the text; these are read in
/// black, so that their look does not depend on it.
pub(crate) fn drawn<'a>(caches: &mut Caches<'a>, glyph: &Type3Glyph<'a>, paint: &Paint<'a>) -> Arc<Outline> {
    let key = (glyph.cache_key(), paint.cache_key());
    if let Some(known) = caches.outlines.drawn.get(&key) {
        return Arc::clone(known);
    }
    let mut read = |color: AlphaColor| {
        let paint = Paint::Color(Color::from_rgba(color));
        let mut recorder = Recorder::inside_glyph(caches);
        glyph.interpret(&mut recorder, Affine::IDENTITY, Affine::IDENTITY, &paint);
        recorder.finish()
    };
    let drawing = read(AlphaColor::BLACK);
    let ink = drawing.elements.iter().map(|element| element.ink).reduce(|all, ink| all.union(&ink));
    let outline = Arc::new(Outline {
        digest: digest(&drawing),
        ink: ink.map(in_em),
        font: None,
        drawing: Some(drawing),
    });
    caches.outlines.drawn.insert(key, Arc::clone(&outline));
    outline
}

/// Of all that is written down about the elements and of the clips that cut them.
fn digest(drawing: &Drawing) -> Digest {
    Digests::default().drawing(drawing)
}

/// Drawings hold others, in tiles, masks and glyphs, and a broken font may nest them deeply with
/// each used many times. So each inner drawing is read once and stands for itself by its digest.
#[derive(Default)]
struct Digests(HashMap<*const Drawing, Digest>);

impl Digests {
    fn drawing(&mut self, drawing: &Drawing) -> Digest {
        if let Some(known) = self.0.get(&std::ptr::from_ref(drawing)) {
            return *known;
        }
        let mut hasher = Hasher::default();
        for element in &drawing.elements {
            let mut line = match &element.content {
                Content::Glyph(glyph) => format!(
                    "{:?}{:?}{:?}{:?}{:?}",
                    glyph.outline.digest, glyph.matrix, glyph.origin, glyph.text, glyph.mode
                ),
                content => format!("{content:?}"),
            };
            let paint = match &element.paint {
                Some(Painted::Tiling(tiling)) => {
                    let cell = self.drawing(&tiling.cell);
                    format!(
                        "{cell:?}{:?}{:?}{:?}{:?}",
                        tiling.step, tiling.matrix, tiling.origin, tiling.opacity
                    )
                }
                paint => format!("{paint:?}"),
            };
            line.push_str(&paint);
            // Writing to a string cannot fail.
            let _ = write!(line, "{:?}", element.blend);
            for clip in drawing.cutting(element) {
                let _ = write!(line, "{:?}{:?}", clip.shape, clip.rule);
            }
            for group in drawing.groups_of(element) {
                let mask = group
                    .mask
                    .as_deref()
                    .map(|mask| (self.drawing(&mask.drawing), &mask.kind, &mask.background, &mask.transfer));
                let _ = write!(line, "{:?}{mask:?}{:?}", group.opacity, group.blend);
            }
            hasher.bytes(line.as_bytes());
        }
        let digest = hasher.finish();
        self.0.insert(drawing, digest);
        digest
    }
}

/// Gives glyphs of Type 3 fonts a sensible size. The matrix of such a font is free: Ghostscript
/// writes one ten times too large and a font size ten times too small. hayro shows neither, so the
/// tallest glyph of each size tells: ascenders and capitals are about 0.75 em high.
pub(crate) fn mend_sizes(drawing: &mut Drawing) {
    let mut tallest: HashMap<u32, f32> = HashMap::new();
    for element in &drawing.elements {
        if let Content::Glyph(glyph) = &element.content
            && let (Some(_), Some(ink)) = (&glyph.outline.drawing, glyph.outline.ink)
        {
            let height = tallest.entry(glyph.size.to_bits()).or_default();
            *height = height.max(ink.height());
        }
    }
    for element in &mut drawing.elements {
        if let Content::Glyph(glyph) = &mut element.content
            && glyph.outline.drawing.is_some()
            && let Some(height) = tallest.get(&glyph.size.to_bits())
            && *height > 0.0
            && !(0.05..2.0).contains(height)
        {
            glyph.size *= height / 0.75;
        }
    }
}

fn in_em(rect: Rect) -> Rect {
    Rect::new(rect.left / UNITS, rect.top / UNITS, rect.right / UNITS, rect.bottom / UNITS)
}

/// "ABCDEF+Name" is a part of the font "Name".
fn without_tag(name: &str) -> &str {
    match name.split_once('+') {
        Some((tag, rest)) if tag.len() == 6 && tag.bytes().all(|byte| byte.is_ascii_uppercase()) => rest,
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::without_tag;

    #[test]
    fn only_the_tag_of_a_subset_is_cut_off() {
        assert_eq!(without_tag("ABCDEF+Lato-Bold"), "Lato-Bold");
        assert_eq!(without_tag("A+B"), "A+B");
    }
}
