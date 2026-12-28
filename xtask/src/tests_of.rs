//! Runs the tests of some crates.
//!
//! With `--package` cargo builds the crates from outside with other features than for the workspace, and
//! nearly everything a second time. So it builds the workspace, which redoes only what changed, and the
//! programs of the chosen crates are called here. Tests in documentation are not among them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::files;

/// What cargo says about something it built.
#[derive(Deserialize)]
struct Artifact {
    manifest_path: PathBuf,
    profile: Profile,
    executable: Option<PathBuf>,
}

#[derive(Deserialize)]
struct Profile {
    test: bool,
}

/// `folders` are those of the crates, from the top of the repository.
pub fn run(folders: &BTreeSet<&str>) -> Result<(), String> {
    let mut build = Command::new("cargo");
    build.args(["test", "--quiet", "--workspace", "--locked", "--no-run"]);
    build.args(["--message-format", "json-render-diagnostics"]).stderr(Stdio::inherit());
    let output = build.output().map_err(|error| format!("cargo test: {error}"))?;
    if !output.status.success() {
        return Err("the tests cannot be built".into());
    }
    let built = programs(&String::from_utf8_lossy(&output.stdout));
    let top = std::env::current_dir().map_err(|error| error.to_string())?;
    let mut failed = Vec::new();
    for folder in folders {
        let folder = std::fs::canonicalize(top.join(folder)).map_err(|error| format!("{folder}: {error}"))?;
        let own = built.iter().filter(|(of, _)| std::fs::canonicalize(of).is_ok_and(|of| of == folder));
        let own: Vec<&Path> = own.map(|(_, program)| program.as_path()).collect();
        if own.is_empty() {
            return Err(format!("{}: cargo built no tests", folder.display()));
        }
        for program in own {
            // cargo calls them in the folder of their crate too.
            if let Err(message) = files::succeeds(Command::new(program).arg("--quiet").current_dir(&folder)) {
                failed.push(message);
            }
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
}

/// The folder of the crate and the program of each test in what cargo writes, one JSON object a line.
fn programs(messages: &str) -> Vec<(PathBuf, PathBuf)> {
    let artifacts = messages.lines().filter_map(|line| serde_json::from_str::<Artifact>(line).ok());
    let tests = artifacts.filter(|artifact| artifact.profile.test);
    let programs = tests
        .filter_map(|artifact| Some((artifact.manifest_path.parent()?.to_owned(), artifact.executable?)));
    programs.collect()
}

#[cfg(test)]
mod tests {
    use super::programs;

    #[test]
    fn the_programs_of_tests_are_read_from_what_cargo_writes() {
        let messages = r#"{"reason": "compiler-artifact", "manifest_path": "/w/a/Cargo.toml", "profile": {"test": true}, "executable": "/t/a-1"}
{"reason": "compiler-artifact", "manifest_path": "/w/a/Cargo.toml", "profile": {"test": false}, "executable": "/t/a"}
{"reason": "compiler-artifact", "manifest_path": "/w/b/Cargo.toml", "profile": {"test": false}, "executable": null}
{"reason": "build-finished", "success": true}"#;
        assert_eq!(programs(messages), [("/w/a".into(), "/t/a-1".into())]);
    }
}
