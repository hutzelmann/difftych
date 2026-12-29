//! What stands on a PDF page, in difftych's own terms.
//!
//! Glyphs, paths, images, links and clips, in pt from the top left of the visible page: the crop
//! box as a viewer shows it, after rotation, y downwards. This crate knows no PDF library, so that
//! the comparison can be tested without one.

mod coarse;
mod digest;
mod document;
mod drawing;
mod geometry;
mod shape;
mod spacing;
mod tight;
mod words;

pub use coarse::Coarse;
pub use digest::{Digest, Hasher};
pub use document::{
    Bookmark, Document, Field, FieldKind, Link, Metadata, Page, PageInfo, Picture, Problem, Rotation, Target,
};
pub use drawing::{
    Blend, Cap, Clip, Color, Content, Drawing, Element, Glyph, Group, Image, Join, Mask, MaskKind, Mode,
    Outline, Paint, Shading, Stroke, Text, Tiling,
};
pub use geometry::{Point, Rect};
pub use shape::{FillRule, Segment, Shape};
pub use words::{LEADER, Word, is_dot, words};
