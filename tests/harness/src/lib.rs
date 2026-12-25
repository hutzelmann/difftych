//! Reads the cases of `tests/cases` and holds a result against what they expect.
//!
//! The format is documented in `tests/README.md`. The result is read as a caller would read it,
//! from its JSON, so nothing here depends on the crates that make it.

pub mod area;
pub mod case;
pub mod check;
pub mod geometry;
pub mod outcome;
pub mod scenarios;
pub mod waiting;
pub mod words;

pub mod facts;

use std::path::PathBuf;

/// The folder of the repository.
pub fn repository() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}
