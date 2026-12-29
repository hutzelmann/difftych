//! What a comparison says, in the shape in which callers read it: the spec `result-format`.
//! Pages count from 1 here, lengths are in pt from the top left of the visible page.

use difftych_model::Rect;
use serde::{Serialize, Serializer};

use crate::Level;
use crate::compare::Rule;

/// The result without what only the files can tell, such as their checksums.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Comparison {
    /// About the whole result.
    pub notes: Vec<Note>,
    /// Pairs with nothing to say about them.
    pub unchanged: Vec<Run>,
    /// All other pairs, in the order of the later document. A removed page stands behind the page
    /// it would follow. Of several pairs with the same page the one that shares the most comes first.
    pub pages: Vec<PagePair>,
    pub links: Vec<Entry>,
    pub outline: Vec<Entry>,
    pub metadata: Vec<Entry>,
}

/// `count` pairs in a row, from the pages `before` and `after` on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Run {
    pub before: usize,
    pub after: usize,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Unchanged,
    Shifted,
    Changed,
    Added,
    Removed,
}

impl From<Level> for Status {
    fn from(level: Level) -> Self {
        match level {
            Level::Unchanged => Self::Unchanged,
            Level::Shifted => Self::Shifted,
            Level::Changed => Self::Changed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PagePair {
    pub before: Option<usize>,
    pub after: Option<usize>,
    pub status: Status,
    /// The page stands at another place in the document.
    pub moved: bool,
    /// For a removed page: the later page it would follow, 0 for the start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follows: Option<usize>,
    /// Width and height of the visible pages, which the boxes of the regions fit.
    #[serde(serialize_with = "sizes")]
    pub size: Sides<Option<[f32; 2]>>,
    pub notes: Vec<Note>,
    pub regions: Sides<Vec<Region>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Sides<T> {
    pub before: T,
    pub after: T,
}

/// A part of a page that changed or shifted; what is not listed is unchanged.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Region {
    #[serde(rename = "box", serialize_with = "corners")]
    pub area: Rect,
    pub level: Level,
    /// How far it moved from before to after, right and down.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "shift")]
    pub by: Option<[f32; 2]>,
    /// The page of the other document it moved to or came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_page: Option<usize>,
}

/// Every value the text names is in a field too.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Note {
    /// One of the codes the spec lists.
    pub code: &'static str,
    /// For people.
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "shift")]
    pub by: Option<[f32; 2]>,
    /// What it was and what it is now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Value>,
    /// For each side the pages of the other document its content went to or came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_pages: Option<Sides<Vec<usize>>>,
    /// The later pages with this cause.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<usize>,
    /// How many words stayed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<Words>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_field: Option<FormField>,
    /// Where it stands on the later page, or on the earlier one if only that has it.
    #[serde(rename = "box", skip_serializing_if = "Option::is_none", serialize_with = "maybe_corners")]
    pub area: Option<Rect>,
    /// The boxes on each side that the note speaks of, from top to bottom.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "both_corners")]
    pub boxes: Option<Sides<Vec<Rect>>>,
    /// The rule that took the difference for noise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<Rule>,
}

/// Which field of a form a note is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FormField {
    pub name: String,
    pub kind: &'static str,
}

/// An old or a new value in a note.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    /// A colour as `#rrggbb`, or `#rrggbbaa` when it is not opaque.
    Text(String),
    /// Of a font, in pt.
    Length(#[serde(serialize_with = "length")] f32),
    /// Width and height, in pt.
    Size(#[serde(serialize_with = "size")] [f32; 2]),
    /// Several texts, such as the numbers that counted on.
    List(Vec<String>),
}

/// Words of the earlier page: how many there are, and how many of them stayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Words {
    pub all: usize,
    pub stayed: usize,
}

/// A link, a bookmark or an entry of the metadata that differs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<EntryStatus>,
    /// Which entry of the metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<&'static str>,
    /// The words of a link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Where a link stands or a bookmark leads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Sides<Option<usize>>>,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryStatus {
    Added,
    Removed,
    Changed,
}

/// Hundredths of a pt are finer than any page needs, and shorter to read than all digits.
fn rounded(value: f32) -> f64 {
    // Adding 0 turns -0 into 0.
    (f64::from(value) * 100.0).round() / 100.0 + 0.0
}

fn length<S: Serializer>(length: &f32, serializer: S) -> Result<S::Ok, S::Error> {
    rounded(*length).serialize(serializer)
}

fn size<S: Serializer>(size: &[f32; 2], serializer: S) -> Result<S::Ok, S::Error> {
    size.map(rounded).serialize(serializer)
}

fn corners<S: Serializer>(area: &Rect, serializer: S) -> Result<S::Ok, S::Error> {
    [area.left, area.top, area.right, area.bottom].map(rounded).serialize(serializer)
}

fn maybe_corners<S: Serializer>(area: &Option<Rect>, serializer: S) -> Result<S::Ok, S::Error> {
    match area {
        Some(area) => corners(area, serializer),
        None => serializer.serialize_none(),
    }
}

fn both_corners<S: Serializer>(boxes: &Option<Sides<Vec<Rect>>>, serializer: S) -> Result<S::Ok, S::Error> {
    let corners = |area: &Rect| [area.left, area.top, area.right, area.bottom].map(rounded);
    let side = |boxes: &[Rect]| boxes.iter().map(corners).collect::<Vec<_>>();
    boxes
        .as_ref()
        .map(|boxes| Sides { before: side(&boxes.before), after: side(&boxes.after) })
        .serialize(serializer)
}

fn sizes<S: Serializer>(size: &Sides<Option<[f32; 2]>>, serializer: S) -> Result<S::Ok, S::Error> {
    let side = |size: Option<[f32; 2]>| size.map(|size| size.map(rounded));
    Sides { before: side(size.before), after: side(size.after) }.serialize(serializer)
}

fn shift<S: Serializer>(by: &Option<[f32; 2]>, serializer: S) -> Result<S::Ok, S::Error> {
    by.map(|by| by.map(rounded)).serialize(serializer)
}
