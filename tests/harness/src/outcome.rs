//! The result of a comparison, as far as the cases look at it. Fields unknown here are ignored.

use serde::Deserialize;

use crate::geometry::Rect;

pub const FORMAT: &str = "difftych-result";
pub const VERSION: u32 = 1;

#[derive(Debug, Deserialize)]
pub struct Outcome {
    pub format: String,
    pub version: u32,
    pub before: Document,
    pub after: Document,
    /// Runs of page pairs with nothing to say about them.
    #[serde(default)]
    pub unchanged: Vec<Run>,
    #[serde(default)]
    pub pages: Vec<Pair>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub links: Vec<Entry>,
    #[serde(default)]
    pub outline: Vec<Entry>,
    #[serde(default)]
    pub metadata: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
pub struct Document {
    pub pages: usize,
}

/// `count` pairs, starting with the pages `before` and `after`.
#[derive(Debug, Deserialize)]
pub struct Run {
    pub before: usize,
    pub after: usize,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Unchanged,
    Shifted,
    Changed,
    Added,
    Removed,
}

impl Status {
    /// The page has no partner in the other PDF.
    pub fn is_one_sided(self) -> bool {
        matches!(self, Self::Added | Self::Removed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Unchanged,
    Shifted,
    Changed,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pair {
    pub before: Option<usize>,
    pub after: Option<usize>,
    pub status: Status,
    #[serde(default)]
    pub moved: bool,
    pub follows: Option<usize>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub regions: Regions,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Regions {
    #[serde(default)]
    pub before: Vec<Region>,
    #[serde(default)]
    pub after: Vec<Region>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Region {
    #[serde(rename = "box")]
    pub rect: Rect,
    pub level: Level,
    pub by: Option<[f64; 2]>,
    pub other_page: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Note {
    pub code: String,
    #[serde(default)]
    pub text: String,
    pub by: Option<[f64; 2]>,
    pub rule: Option<String>,
    #[serde(default)]
    pub pages: Vec<usize>,
    /// Of another kind for each code.
    pub before: Option<serde_json::Value>,
    pub after: Option<serde_json::Value>,
    #[serde(rename = "box")]
    pub area: Option<[f64; 4]>,
}

/// A link, bookmark or metadata entry that differs.
#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub status: Option<String>,
    pub field: Option<String>,
    pub text: Option<String>,
    /// Where a link stands or a bookmark leads. Metadata has no page.
    pub page: Option<Sides>,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// The page of an entry in each PDF, none where the entry does not exist.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Sides {
    pub before: Option<usize>,
    pub after: Option<usize>,
}

impl Outcome {
    pub fn read(json: &[u8]) -> Result<Self, String> {
        let outcome: Self =
            serde_json::from_slice(json).map_err(|error| format!("cannot read the result: {error}"))?;
        if outcome.format != FORMAT || outcome.version != VERSION {
            return Err(format!(
                "the result is {} {}, not {FORMAT} {VERSION}",
                outcome.format, outcome.version
            ));
        }
        Ok(outcome)
    }

    /// All pairs, the runs of unchanged ones written out.
    pub fn pairs(&self) -> Vec<Pair> {
        let pair = |run: &Run, i: usize| Pair {
            before: Some(run.before + i),
            after: Some(run.after + i),
            status: Status::Unchanged,
            moved: false,
            follows: None,
            notes: Vec::new(),
            regions: Regions::default(),
        };
        let runs = self.unchanged.iter().flat_map(|run| (0..run.count).map(move |i| pair(run, i)));
        runs.chain(self.pages.iter().cloned()).collect()
    }
}
