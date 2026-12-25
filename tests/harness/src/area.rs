//! How a case names a place on a page, and what it says about the shift there.

use serde::Deserialize;

use crate::geometry::Rect;
use crate::words::{self, Word};

/// `"a word or phrase"`, `[left, top, right, bottom]`, or a table with more to say.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Area {
    Text(String),
    Box(Rect),
    Full(Full),
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Full {
    pub text: Option<String>,
    pub nth: Option<usize>,
    #[serde(rename = "box")]
    pub rect: Option<Rect>,
    /// How far it moved from before to after, right and down, in pt.
    pub by: Option<[f64; 2]>,
    /// The page of the other PDF it moved to or came from.
    pub other_page: Option<usize>,
}

/// An area with its place found.
#[derive(Debug, Clone)]
pub struct Place {
    pub name: String,
    pub rects: Vec<Rect>,
    pub by: Option<[f64; 2]>,
    pub other_page: Option<usize>,
}

impl Area {
    pub fn locate(&self, words: &[Word], page: usize) -> Result<Place, String> {
        let full = match self {
            Self::Text(text) => Full { text: Some(text.clone()), ..Full::default() },
            Self::Box(rect) => Full { rect: Some(*rect), ..Full::default() },
            Self::Full(full) => full.clone(),
        };
        let (name, rects) = match (&full.text, full.rect) {
            (Some(text), None) => (format!("{text:?}"), words::find(words, page, text, full.nth)?),
            (None, Some(rect)) if full.nth.is_none() && rect.is_ordered() => (rect.to_string(), vec![rect]),
            _ => {
                return Err(format!(
                    "an area needs a text (with nth) or a box [left, top, right, bottom]: {full:?}"
                ));
            }
        };
        Ok(Place { name, rects, by: full.by, other_page: full.other_page })
    }
}
