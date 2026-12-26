//! hayro's terms in difftych's.

use difftych_model::{
    Blend, Cap, Color, Digest, FillRule, Hasher, Join, Mode, Point, Rect, Segment, Shading, Shape, Stroke,
};
use hayro_interpret::color::AlphaColor;
use hayro_interpret::kurbo::{self, Affine, BezPath, PathEl};
use hayro_interpret::pattern::ShadingPattern;
use hayro_interpret::shading::{Shading as PdfShading, ShadingFunction, ShadingType};
use hayro_interpret::{self as hayro, BlendMode, StrokeProps};

pub(crate) fn affine(coefficients: [f64; 6]) -> Affine {
    Affine::new(coefficients)
}

/// The part that turns and stretches, and the part that moves.
pub(crate) fn split(transform: Affine) -> ([f32; 4], Point) {
    let [a, b, c, d, x, y] = transform.as_coeffs().map(|value| value as f32);
    ([a, b, c, d], Point::new(x, y))
}

pub(crate) fn point(point: kurbo::Point) -> Point {
    Point::new(point.x as f32, point.y as f32)
}

pub(crate) fn rect(rect: kurbo::Rect) -> Rect {
    Rect::new(rect.x0 as f32, rect.y0 as f32, rect.x1 as f32, rect.y1 as f32)
}

pub(crate) fn to_kurbo(rect: &Rect) -> kurbo::Rect {
    kurbo::Rect::new(rect.left.into(), rect.top.into(), rect.right.into(), rect.bottom.into())
}

pub(crate) fn shape(path: &BezPath) -> Shape {
    let segment = |element: &PathEl| match *element {
        PathEl::MoveTo(to) => Segment::Move(point(to)),
        PathEl::LineTo(to) => Segment::Line(point(to)),
        PathEl::QuadTo(control, to) => Segment::Quad(point(control), point(to)),
        PathEl::CurveTo(first, second, to) => Segment::Cubic(point(first), point(second), point(to)),
        PathEl::ClosePath => Segment::Close,
    };
    Shape(path.elements().iter().map(segment).collect())
}

/// The exact points of an outline.
pub(crate) fn outline_digest(path: &BezPath) -> Digest {
    let mut hasher = Hasher::default();
    for element in path.elements() {
        let (kind, points) = match *element {
            PathEl::MoveTo(a) => (1, [Some(a), None, None]),
            PathEl::LineTo(a) => (2, [Some(a), None, None]),
            PathEl::QuadTo(a, b) => (3, [Some(a), Some(b), None]),
            PathEl::CurveTo(a, b, c) => (4, [Some(a), Some(b), Some(c)]),
            PathEl::ClosePath => (5, [None; 3]),
        };
        hasher.word(kind);
        for point in points.into_iter().flatten() {
            hasher.number(point.x);
            hasher.number(point.y);
        }
    }
    hasher.finish()
}

pub(crate) fn fill_rule(rule: hayro::FillRule) -> FillRule {
    match rule {
        hayro::FillRule::NonZero => FillRule::NonZero,
        hayro::FillRule::EvenOdd => FillRule::EvenOdd,
    }
}

pub(crate) fn stroke(props: &StrokeProps, transform: Affine) -> Stroke {
    let scale = transform.determinant().abs().sqrt() as f32;
    let (pen, _) = split(transform * Affine::scale(props.line_width.into()));
    Stroke {
        pen,
        cap: match props.line_cap {
            kurbo::Cap::Butt => Cap::Butt,
            kurbo::Cap::Round => Cap::Round,
            kurbo::Cap::Square => Cap::Square,
        },
        join: match props.line_join {
            kurbo::Join::Miter => Join::Miter,
            kurbo::Join::Round => Join::Round,
            kurbo::Join::Bevel => Join::Bevel,
        },
        miter_limit: props.miter_limit,
        dashes: props.dash_array.iter().map(|length| length * scale).collect(),
        dash_offset: props.dash_offset * scale,
    }
}

/// The box around the ink of a shape. A stroke reaches out by half its width; at the ends of a
/// straight upright line without caps it does not, since rules in tables are such lines.
pub(crate) fn ink(path: &BezPath, mode: &Mode) -> Rect {
    let bounds = rect(kurbo::Shape::bounding_box(path));
    let Mode::Stroke(stroke) = mode else { return bounds };
    let half = stroke.width() / 2.0;
    let straight = matches!(path.elements(), [PathEl::MoveTo(_), PathEl::LineTo(_)]);
    let mut ink = bounds.grown(half);
    if straight && stroke.cap == Cap::Butt {
        if bounds.height() == 0.0 {
            (ink.left, ink.right) = (bounds.left, bounds.right);
        } else if bounds.width() == 0.0 {
            (ink.top, ink.bottom) = (bounds.top, bounds.bottom);
        }
    }
    ink
}

pub(crate) fn color(color: AlphaColor) -> Color {
    Color(color.to_rgba8())
}

/// 0 to 1 in 256 steps.
pub(crate) fn opacity(opacity: f32) -> u8 {
    (opacity.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub(crate) fn blend(mode: BlendMode) -> Blend {
    match mode {
        BlendMode::Normal => Blend::Normal,
        BlendMode::Multiply => Blend::Multiply,
        BlendMode::Screen => Blend::Screen,
        BlendMode::Overlay => Blend::Overlay,
        BlendMode::Darken => Blend::Darken,
        BlendMode::Lighten => Blend::Lighten,
        BlendMode::ColorDodge => Blend::ColorDodge,
        BlendMode::ColorBurn => Blend::ColorBurn,
        BlendMode::HardLight => Blend::HardLight,
        BlendMode::SoftLight => Blend::SoftLight,
        BlendMode::Difference => Blend::Difference,
        BlendMode::Exclusion => Blend::Exclusion,
        BlendMode::Hue => Blend::Hue,
        BlendMode::Saturation => Blend::Saturation,
        BlendMode::Color => Blend::Color,
        BlendMode::Luminosity => Blend::Luminosity,
    }
}

/// A shading with the digest of what [`shading_digest`] covers.
pub(crate) fn shading(pattern: &ShadingPattern, content: Digest) -> Shading {
    let mut hasher = Hasher::default();
    hasher.digest(content);
    // The box of a shading is given in page coordinates here; back to its own, so that a shading
    // that moved keeps its digest. Hundredths of a pt take up the rounding of that way.
    if let Some(clip) = &pattern.shading.clip_path {
        let bounds = kurbo::Shape::bounding_box(&(pattern.matrix.inverse() * clip.clone()));
        [bounds.x0, bounds.y0, bounds.x1, bounds.y1]
            .iter()
            .for_each(|value| hasher.number((value * 100.0).round()));
    }
    if let Some(transfer) = &pattern.transfer_function {
        hasher.bytes(format!("{:?}", transfer_samples(transfer)).as_bytes());
    }
    let (matrix, origin) = split(pattern.matrix);
    Shading { digest: hasher.finish(), matrix, origin, opacity: opacity(pattern.opacity) }
}

/// The box around a mesh on the page. Outside of it a mesh without a background shows nothing.
pub(crate) fn mesh_bounds(pattern: &ShadingPattern) -> Option<Rect> {
    let corners: Vec<kurbo::Point> = match &*pattern.shading.shading_type {
        ShadingType::TriangleMesh { triangles, .. } => triangles
            .iter()
            .flat_map(|triangle| triangle.vertices.iter().map(|corner| corner.point))
            .collect(),
        ShadingType::PatchMesh { patches, .. } => {
            patches.iter().flat_map(|patch| patch.control_points.as_flattened().iter().copied()).collect()
        }
        _ => return None,
    };
    let on_page = corners.into_iter().map(|corner| point(pattern.matrix * corner));
    Rect::around(on_page).filter(|_| pattern.shading.background.is_none())
}

fn transfer_samples(transfer: &hayro::ActiveTransferFunction) -> Vec<[u8; 4]> {
    let gray = |i: u8| AlphaColor::from_rgb8(i, i, i);
    (0..=255).map(|i| transfer.apply(&gray(i)).to_rgba8()).collect()
}

/// Kind, geometry, colours and background. hayro writes these out in full with `Debug`, except the
/// profile of a colour space, so some of the colours are added as they come out.
pub(crate) fn shading_digest(shading: &PdfShading) -> Digest {
    let mut hasher = Hasher::default();
    let kind = &*shading.shading_type;
    hasher.bytes(format!("{kind:?} {:?} {:?}", shading.color_space, shading.background).as_bytes());
    let components = usize::from(shading.color_space.num_components());
    let mut sample = |function: Option<&ShadingFunction>, input: &[f32]| {
        let mut values = vec![0.0; components.max(input.len())];
        match function {
            Some(function) => {
                values.resize(function.num_outputs(), 0.0);
                if function.eval(input, &mut values).is_none() {
                    return;
                }
            }
            None => values[..input.len()].copy_from_slice(input),
        }
        hasher.bytes(&shading.color_space.to_rgba(&values, 1.0).to_rgba8());
    };
    match kind {
        ShadingType::RadialAxial { domain: [from, to], function, .. } => {
            (0..=16).for_each(|i| sample(Some(function), &[from + (to - from) * i as f32 / 16.0]));
        }
        ShadingType::FunctionBased { domain: [x0, x1, y0, y1], function, .. } => {
            let at = |from: f32, to: f32, i: i32| from + (to - from) * i as f32 / 4.0;
            (0..25).for_each(|i| sample(Some(function), &[at(*x0, *x1, i % 5), at(*y0, *y1, i / 5)]));
        }
        ShadingType::TriangleMesh { function: None, .. } | ShadingType::PatchMesh { function: None, .. } => {
            (0..components).for_each(|i| {
                let mut one = vec![0.0; components];
                one[i] = 1.0;
                sample(None, &one);
            });
        }
        ShadingType::TriangleMesh { function, .. } | ShadingType::PatchMesh { function, .. } => {
            (0..=16).for_each(|i| sample(function.as_ref(), &[i as f32 / 16.0]));
        }
        ShadingType::Dummy => {}
    }
    hasher.finish()
}
