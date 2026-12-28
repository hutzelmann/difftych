//! `cargo xtask speed`: comparing the lecture of 90 pages must stay within a fixed time.
//!
//! The time the processor works for difftych counts, of all its threads together, so that other
//! programs have little say.

use std::path::Path;
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::files;

/// The most a comparison may take, in hundredths of a second: more than three times what it takes on a busy laptop from 2023.
const MOST: u64 = 30;
/// So many runs; the fastest counts.
const RUNS: usize = 5;
const LECTURE: &str = "tests/decks/lecture";
/// What the lecture is compared with, and what that shows. In `dated.pdf` no page equals an earlier one,
/// so all of them are read and compared.
const VERSIONS: &[(&str, &str)] =
    &[("deck_v2.pdf", "a few pages differ"), ("dated.pdf", "every page differs")];

#[derive(Deserialize)]
struct Metadata {
    target_directory: String,
}

pub fn run() -> Result<(), String> {
    if spent().is_none() {
        println!("speed: not measured, this system does not tell the time of a program in /proc");
        return Ok(());
    }
    files::succeeds(
        Command::new("cargo").args(["build", "--quiet", "--profile", "speed", "--locked"]).args([
            "--package",
            "difftych-cli",
            "--bin",
            "difftych",
        ]),
    )?;
    let json = files::output("cargo", &["metadata", "--format-version", "1", "--no-deps", "--locked"])?;
    let metadata: Metadata =
        serde_json::from_slice(&json).map_err(|error| format!("cargo metadata: {error}"))?;
    let program = Path::new(&metadata.target_directory).join("speed/difftych");
    let mut slow = Vec::new();
    for (version, what) in VERSIONS {
        let times = (0..RUNS).map(|_| time(&program, version)).collect::<Result<Vec<_>, _>>()?;
        let fastest = times.into_iter().min().unwrap_or_default();
        println!("speed: {} s of at most {} s when {what}", seconds(fastest), seconds(MOST));
        if fastest > MOST {
            slow.push(format!("{LECTURE}/{version}: {} s", seconds(fastest)));
        }
    }
    crate::report("Comparing takes too long (xtask/src/speed.rs)", &slow)
}

fn seconds(hundredths: u64) -> String {
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

fn time(program: &Path, version: &str) -> Result<u64, String> {
    let before = spent().unwrap_or_default();
    let mut command = Command::new(program);
    command.args(["compare", &format!("{LECTURE}/deck.pdf"), &format!("{LECTURE}/{version}")]);
    files::succeeds(command.stdout(Stdio::null()))?;
    Ok(spent().unwrap_or_default() - before)
}

/// How long the processor worked for all programs this one has called and waited for, in hundredths of
/// a second.
fn spent() -> Option<u64> {
    of_children(&std::fs::read_to_string("/proc/self/stat").ok()?)
}

/// The name of the program comes second, in brackets, and may hold anything. `cutime` and `cstime` are
/// the entries 16 and 17.
fn of_children(stat: &str) -> Option<u64> {
    let (_, entries) = stat.rsplit_once(')')?;
    let mut times = entries.split_whitespace().skip(13).map(|time| time.parse::<u64>().ok());
    Some(times.next()?? + times.next()??)
}

#[cfg(test)]
mod tests {
    use super::{of_children, seconds};

    #[test]
    fn the_times_of_the_children_are_found_behind_any_name() {
        let stat = "7 (a) b (c) S 1 2 3 4 5 6 7 8 9 10 11 12 130 140 20 0 1";
        assert_eq!(of_children(stat), Some(270));
        assert_eq!(of_children("7 (a) S 1 2"), None);
    }

    #[test]
    fn long_times_are_written_out_too() {
        assert_eq!([4, 274].map(seconds), ["0.04", "2.74"]);
    }
}
