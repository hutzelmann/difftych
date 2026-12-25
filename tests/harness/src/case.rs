//! `case.toml`: what a case compares and what must come out.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::area::{Area, Place};
use crate::facts::{Fact, NoteWanted};
use crate::geometry::Rect;
use crate::outcome::{Level, Status};
use crate::scenarios::Scenario;
use crate::words::{self, Word};

/// The content of a `case.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub spec: String,
    pub scenario: String,
    /// Further scenarios this case proves.
    #[serde(default)]
    pub also: Vec<Scenario>,
    /// What the PDFs were made from.
    pub source: Vec<PathBuf>,
    /// The command that makes them, when it is not one pdflatex call for each .tex source.
    pub build: Option<String>,
    #[serde(default)]
    pub files: Files,
    /// Further arguments for `difftych compare`.
    #[serde(default)]
    pub args: Vec<String>,
    /// The comparison must fail with a message that contains this.
    pub fails: Option<String>,
    #[serde(default)]
    pub tolerance: Tolerance,
    #[serde(default)]
    pub other_pages: OtherPages,
    #[serde(default)]
    pub document: Document,
    #[serde(default, rename = "page")]
    pub pages: Vec<Page>,
}

/// The two PDFs, when they are not `before.pdf` and `after.pdf` of the case's own folder.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Files {
    pub before: PathBuf,
    pub after: PathBuf,
}

impl Default for Files {
    fn default() -> Self {
        Self { before: "before.pdf".into(), after: "after.pdf".into() }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Tolerance {
    /// Reported boxes count this much larger, in pt.
    pub place: f64,
    /// How far a reported box may reach beyond the area it belongs to, in pt.
    pub spill: f64,
    /// The share of an area that must have the expected level.
    pub cover: f64,
    /// The share of a reported box that may lie where nothing is expected.
    pub stray: f64,
    /// How far a reported shift may be off, in pt.
    pub by: f64,
}

impl Default for Tolerance {
    fn default() -> Self {
        Self { place: 0.5, spill: 4.0, cover: 0.6, stray: 0.1, by: 0.1 }
    }
}

/// What holds for the pages that no `[[page]]` names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OtherPages {
    #[default]
    Unchanged,
    Any,
}

/// What the result says beside the pages. A list that is left out is not checked.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub notes: Option<Vec<NoteWanted>>,
    pub links: Option<Vec<Fact>>,
    pub outline: Option<Vec<Fact>>,
    pub metadata: Option<Vec<Fact>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub before: Option<usize>,
    pub after: Option<usize>,
    pub status: Status,
    /// The page stands at another place in the document.
    #[serde(default)]
    pub moved: Moved,
    /// For a removed page: the page of the later PDF it would follow, 0 for the start.
    pub follows: Option<usize>,
    pub notes: Option<Vec<NoteWanted>>,
    #[serde(default)]
    pub expect: Expect,
}

/// Whether a pair must be reported as moved.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged, expecting = "moved is true, false, \"any\" or { one_of = \"a name\" }")]
pub enum Moved {
    Is(bool),
    Unchecked(Unchecked),
    OneOf(OneOf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unchecked {
    Any,
}

/// Exactly one of the pairs with the same name is moved.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OneOf {
    pub one_of: String,
}

impl Default for Moved {
    fn default() -> Self {
        Self::Is(false)
    }
}

impl Moved {
    /// What this pair alone must say; none when that is open.
    pub fn fixed(&self) -> Option<bool> {
        if let Self::Is(moved) = self { Some(*moved) } else { None }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    pub before: Option<Side>,
    pub after: Option<Side>,
}

/// The levels on one page. What stands in no list has the level `rest`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Side {
    #[serde(default)]
    pub changed: Vec<Area>,
    #[serde(default)]
    pub shifted: Vec<Area>,
    #[serde(default)]
    pub unchanged: Vec<Area>,
    /// Shifted or unchanged, both are right.
    #[serde(default)]
    pub not_changed: Vec<Area>,
    /// Not checked.
    #[serde(default)]
    pub any: Vec<Area>,
    /// Boxes that each hold one insertion spot: the narrow mark where the other side has more.
    #[serde(default)]
    pub spots: Vec<Rect>,
    #[serde(default)]
    pub rest: Rest,
    /// The result may have at most this many boxes here, insertion spots not counted.
    pub boxes_at_most: Option<usize>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rest {
    #[default]
    Unchanged,
    Shifted,
    Changed,
    NotChanged,
    Any,
}

/// The levels a place may have, from the least to the greatest.
pub type Allowed = (Level, Level);

impl Rest {
    pub fn allowed(self) -> Allowed {
        match self {
            Self::Unchanged => (Level::Unchanged, Level::Unchanged),
            Self::Shifted => (Level::Shifted, Level::Shifted),
            Self::Changed => (Level::Changed, Level::Changed),
            Self::NotChanged => (Level::Unchanged, Level::Shifted),
            Self::Any => (Level::Unchanged, Level::Changed),
        }
    }
}

impl Side {
    /// All areas with the levels each may have.
    pub fn places(&self, words: &[Word], page: usize) -> Result<Vec<(Allowed, Place)>, String> {
        if let Some(spot) = self.spots.iter().find(|spot| !spot.is_ordered()) {
            return Err(format!("a spot needs a box [left, top, right, bottom], not {spot}"));
        }
        let lists = [
            (Rest::Changed, &self.changed),
            (Rest::Shifted, &self.shifted),
            (Rest::Unchanged, &self.unchanged),
            (Rest::NotChanged, &self.not_changed),
            (Rest::Any, &self.any),
        ];
        let areas = lists.into_iter().flat_map(|(level, areas)| areas.iter().map(move |area| (level, area)));
        areas.map(|(level, area)| Ok((level.allowed(), area.locate(words, page)?))).collect()
    }
}

/// A case with its files found and read.
#[derive(Debug)]
pub struct Loaded {
    pub case: Case,
    pub before: Input,
    pub after: Input,
}

/// One PDF of a case.
#[derive(Debug)]
pub struct Input {
    pub pdf: PathBuf,
    pub words: Vec<Word>,
}

impl Loaded {
    /// Reads the case in `folder` and checks that it can be held against a result.
    pub fn read(folder: &Path) -> Result<Self, String> {
        let case = Case::read(folder)?;
        let before = Input::read(folder, &case.files.before, case.fails.is_some())?;
        let after = Input::read(folder, &case.files.after, case.fails.is_some())?;
        let loaded = Self { case, before, after };
        loaded.check_pages()?;
        Ok(loaded)
    }

    /// Every named place must exist, and what is not said must be left out on purpose.
    fn check_pages(&self) -> Result<(), String> {
        if self.case.fails.is_some() && !self.case.pages.is_empty() {
            return Err("a comparison that fails has no pages".into());
        }
        for page in &self.case.pages {
            page.check().map_err(|error| format!("{}: {error}", page.name()))?;
            for (side, number, words) in page.sides(self) {
                side.places(words, number).map_err(|error| format!("{}: {error}", page.name()))?;
            }
        }
        if let Some((name, _)) = self.case.moved_groups().iter().find(|(_, pages)| pages.len() < 2) {
            return Err(format!("moved: only one pair is one_of {name:?}, there must be two or more"));
        }
        Ok(())
    }
}

impl Page {
    pub fn name(&self) -> String {
        pair_name(self.before, self.after)
    }

    /// The sides something is expected on, with page number and words.
    pub fn sides<'a>(&'a self, loaded: &'a Loaded) -> Vec<(&'a Side, usize, &'a [Word])> {
        let before = self
            .expect
            .before
            .as_ref()
            .zip(self.before)
            .map(|(side, page)| (side, page, &*loaded.before.words));
        let after =
            self.expect.after.as_ref().zip(self.after).map(|(side, page)| (side, page, &*loaded.after.words));
        before.into_iter().chain(after).collect()
    }

    fn check(&self) -> Result<(), String> {
        let one_sided = match self.status {
            Status::Added => self.before.is_some() || self.after.is_none(),
            Status::Removed => self.before.is_none() || self.after.is_some(),
            _ => self.before.is_none() || self.after.is_none(),
        };
        if one_sided {
            return Err(format!("the page numbers do not fit the status {:?}", self.status));
        }
        if self.follows.is_some() && self.status != Status::Removed {
            return Err("only a removed page has follows".into());
        }
        if self.expect.before.is_some() && self.before.is_none()
            || self.expect.after.is_some() && self.after.is_none()
        {
            return Err("levels are expected on a page that does not exist".into());
        }
        if self.status.is_one_sided() && (self.expect.before.is_some() || self.expect.after.is_some()) {
            return Err("an added or removed page has no regions, so no levels are expected on it".into());
        }
        let must_say = matches!(self.status, Status::Shifted | Status::Changed);
        if must_say && (self.expect.before.is_none() || self.expect.after.is_none()) {
            return Err("say what is expected on both sides, an empty table for nothing marked".into());
        }
        Ok(())
    }
}

/// "page 3 → 4", with "none" for a side that has no page.
pub fn pair_name(before: Option<usize>, after: Option<usize>) -> String {
    let number = |page: Option<usize>| page.map_or("none".into(), |page| page.to_string());
    format!("page {} → {}", number(before), number(after))
}

impl Case {
    pub fn read(folder: &Path) -> Result<Self, String> {
        let path = folder.join("case.toml");
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let case: Self = toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        if folder.file_name().and_then(|name| name.to_str()) != Some(&case.id) {
            return Err(format!("{}: the id {:?} is not the name of the folder", path.display(), case.id));
        }
        if case.source.is_empty() {
            return Err(format!("{}: source names nothing the PDFs were made from", path.display()));
        }
        if let Some(missing) = case.source.iter().find(|source| !folder.join(source).is_file()) {
            return Err(format!("{}: there is no source {}", path.display(), missing.display()));
        }
        Ok(case)
    }

    /// The pairs of which exactly one is moved, by the name they share.
    pub fn moved_groups(&self) -> BTreeMap<&str, Vec<&Page>> {
        let mut groups: BTreeMap<&str, Vec<&Page>> = BTreeMap::new();
        for page in &self.pages {
            if let Moved::OneOf(group) = &page.moved {
                groups.entry(&group.one_of).or_default().push(page);
            }
        }
        groups
    }

    /// All scenarios the case proves.
    pub fn scenarios(&self) -> Vec<Scenario> {
        let own = Scenario { spec: self.spec.clone(), scenario: self.scenario.clone() };
        std::iter::once(own).chain(self.also.iter().cloned()).collect()
    }
}

impl Input {
    /// A PDF that is meant to be unreadable has no word file, and may be missing.
    fn read(folder: &Path, file: &Path, may_be_broken: bool) -> Result<Self, String> {
        let pdf = folder.join(file);
        let words_file = pdf.with_extension("words");
        if may_be_broken && !words_file.exists() {
            return Ok(Self { pdf, words: Vec::new() });
        }
        let bytes = std::fs::read(&pdf).map_err(|error| format!("{}: {error}", pdf.display()))?;
        let words = words::read(&words_file, &bytes)?;
        Ok(Self { pdf, words })
    }
}

/// The folders of all cases by name.
pub fn folders(cases: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    let entries = std::fs::read_dir(cases).map_err(|error| format!("{}: {error}", cases.display()))?;
    let mut folders = BTreeMap::new();
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            folders.insert(name, path);
        }
    }
    Ok(folders)
}
