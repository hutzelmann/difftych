//! A document: what is known of its pages without reading them, and one page once it was read.

use crate::{Drawing, Point, Rect, Word};

/// Everything beside the drawings. Cheap to read, also for a long document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    pub pages: Vec<PageInfo>,
    /// In the order of the outline, each with its depth.
    pub bookmarks: Vec<Bookmark>,
    pub metadata: Metadata,
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageInfo {
    /// Width and height of the visible page, after rotation.
    pub size: [f32; 2],
    /// As the PDF gives it: in its own coordinates, before rotation, y upwards.
    pub media_box: Rect,
    /// The visible part, in the same coordinates.
    pub crop_box: Rect,
    pub rotation: Rotation,
    /// The name of the page, if the PDF names its pages.
    pub label: Option<String>,
    pub links: Vec<Link>,
    /// The fields of a form, in the order of the PDF.
    pub fields: Vec<Field>,
}

/// One place of a form to fill in. A viewer may draw its value by itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// With the names of the groups it is in, such as "address.town".
    pub name: String,
    pub kind: FieldKind,
    /// Which one of the radio buttons with this name it is.
    pub option: String,
    /// "on" or "off" for boxes and radio buttons, what is printed on a button, "signed" for a
    /// signature.
    pub value: String,
    pub area: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FieldKind {
    Text,
    /// One or several entries of a list.
    Choice,
    CheckBox,
    RadioButton,
    Button,
    Signature,
}

/// How far a viewer turns the page, clockwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rotation {
    #[default]
    None,
    Quarter,
    Half,
    ThreeQuarters,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub area: Rect,
    pub target: Target,
}

/// Where a link or a bookmark leads.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Address(String),
    /// A place in the same document, `page` counted from 0.
    Page {
        page: usize,
        at: Option<Point>,
        /// The name of the place, if it has one.
        name: Option<String>,
    },
    /// Another action, such as another file: its kind and what it names.
    Other {
        action: String,
        value: String,
    },
    /// A place that does not exist, with its name if it has one.
    Nowhere(Option<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub title: String,
    /// 0 for the outermost ones.
    pub depth: usize,
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Metadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
    /// The program the source was written for.
    pub creator: Option<String>,
    /// The program that wrote the PDF.
    pub producer: Option<String>,
    pub created: Option<String>,
    pub modified: Option<String>,
}

/// One page that was read.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub drawing: Drawing,
    pub words: Vec<Word>,
    /// What could not be read. The page may show more than the drawing says.
    pub problems: Vec<Problem>,
}

/// Something in the PDF that is broken or not understood, while the rest could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    /// Some of the content of the page is missing, altered or cannot be understood.
    DamagedContent,
    /// A font is missing or cannot be used; its text stands in another one.
    UnreadableFont,
    /// The picture of an annotation is missing.
    UnreadableAnnotation,
    /// An image cannot be decoded. For some kinds only seen when the page is drawn.
    UnreadableImage,
    /// The document announces more pages than can be found.
    MissingPages,
    /// The end of the file is missing or does not say where the parts are, so they were searched
    /// for, or parts that are packed together are damaged. Any of them may be missing.
    DamagedFile,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::DamagedContent => "the content is damaged and may be incomplete",
            Self::UnreadableFont => "a font cannot be read, its text is taken in another one",
            Self::UnreadableAnnotation => "an annotation has no readable picture",
            Self::UnreadableImage => "an image cannot be read",
            Self::MissingPages => "some pages of the document cannot be found",
            Self::DamagedFile => "the file is damaged, some of it may be missing",
        })
    }
}

/// A page as pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue, row by row from the top, on white paper.
    pub pixels: Vec<u8>,
    pub problems: Vec<Problem>,
}
