//! Clippy holds functions to the limits of clippy.toml; here it is refused to take that out of
//! force: by an attribute, by another configuration, or by a crate or workspace without the lints.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::Deserialize;
use toml::{Table, Value};

use crate::files;

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
}

/// The two lints that hold functions to their limits.
const NEEDED: &[&str] = &["too_many_lines", "cognitive_complexity"];

/// An attribute for the two lints, the older name of one, or a group that holds them or everything.
const OFF: &str = r#"(?x)\#\s*!?\s*\[ [^\]]* \b(allow|expect)\s*\( (
    [^\]]* \bclippy\s*::\s*(too_many_lines|cognitive_complexity|cyclomatic_complexity
        |all|cargo|complexity|correctness|nursery|pedantic|perf|restriction|style|suspicious)\b
    | ([^\]"]*[,\s])? warnings\b )"#;

/// Whether every crate takes the lints of the workspace, and the workspace has them.
pub fn check_manifests() -> Result<Vec<String>, String> {
    let read = |path: &Path| {
        let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        toml::from_str::<Table>(&text).map_err(|error| format!("{}: {error}", path.display()))
    };
    let mut violations = workspace_without_limits(&read(Path::new("Cargo.toml"))?);
    let json = files::output("cargo", &["metadata", "--format-version", "1", "--no-deps", "--locked"])?;
    let metadata: Metadata =
        serde_json::from_slice(&json).map_err(|error| format!("cargo metadata: {error}"))?;
    for Package { name, manifest_path } in metadata.packages {
        if !has_lints(&read(&manifest_path)?) {
            violations.push(format!("{name}: its Cargo.toml lacks `[lints] workspace = true`"));
        }
    }
    Ok(violations)
}

fn has_lints(manifest: &Table) -> bool {
    let lints = manifest.get("lints").and_then(|lints| lints.get("workspace"));
    lints.and_then(Value::as_bool) == Some(true)
}

fn workspace_without_limits(manifest: &Table) -> Vec<String> {
    let lints = manifest.get("workspace").and_then(|workspace| workspace.get("lints"));
    let clippy = lints.and_then(|lints| lints.get("clippy"));
    let mut violations = Vec::new();
    for name in NEEDED {
        let level = clippy.and_then(|clippy| clippy.get(name)).and_then(level);
        if !level.is_some_and(|level| ["warn", "deny", "forbid"].contains(&level)) {
            violations.push(format!("Cargo.toml: [workspace.lints.clippy] needs {name} = \"warn\""));
        }
    }
    // With a higher priority a group wins over the lints in it, so none may be allowed.
    let groups = ["all", "complexity", "cyclomatic_complexity", "nursery", "pedantic"];
    for name in groups {
        if clippy.and_then(|clippy| clippy.get(name)).and_then(level) == Some("allow") {
            violations.push(format!("Cargo.toml: [workspace.lints.clippy] allows {name}"));
        }
    }
    violations
}

/// The level of a lint, written `"warn"` or `{ level = "warn", priority = 1 }`.
fn level(lint: &Value) -> Option<&str> {
    lint.as_str().or_else(|| lint.get("level")?.as_str())
}

/// What a text file of the repository does against the lints. All are read, not only `.rs`, since
/// `include!` takes code from any file.
pub fn check(path: &Path, text: &str) -> Vec<String> {
    let mut violations = Vec::new();
    if Regex::new(OFF).is_ok_and(|off| off.is_match(text)) {
        violations.push(format!("{}: switches off a limit for functions", path.display()));
    }
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
    if ["clippy.toml", ".clippy.toml"].contains(&name) && path != Path::new("clippy.toml") {
        violations.push(format!("{}: only the clippy.toml at the root may exist", path.display()));
    }
    let in_cargo = path.parent().is_some_and(|folder| folder.ends_with(".cargo"));
    if in_cargo && ["config.toml", "config"].contains(&name) {
        for word in ["CLIPPY_CONF_DIR", "clippy::"] {
            if text.contains(word) {
                violations.push(format!("{}: {word} changes the limits for functions", path.display()));
            }
        }
    }
    violations
}

#[cfg(test)]
mod tests {
    use super::{check, has_lints, workspace_without_limits};
    use std::path::Path;

    fn found(path: &str, text: &str) -> usize {
        check(Path::new(path), text).len()
    }

    /// Put together here, so that the check does not find its own examples.
    fn allow(lints: &str) -> String {
        format!("#[{}({lints})]", "allow")
    }

    #[test]
    fn switching_off_a_limit_is_found() {
        let found = |attribute: &str| found("src/lib.rs", attribute);
        assert_eq!(found(&allow("clippy::too_many_lines, reason = \"long\"")), 1);
        assert_eq!(found(&allow("dead_code")), 0);
        assert_eq!(found(&allow("clippy::allow_attributes, reason = \"no\"")), 0);
        for group in ["all", "pedantic", "nursery", "restriction", "complexity"] {
            assert_eq!(found(&allow(&format!("clippy::{group}"))), 1, "{group}");
            assert_eq!(found(&format!("#![{}(clippy::{group})]", "expect")), 1, "{group}");
        }
        assert_eq!(found(&allow("dead_code, // (old)\nclippy::all")), 1);
        assert_eq!(found(&format!("#[cfg_attr(test, {}(clippy::all))]", "allow")), 1);
        assert_eq!(found(&allow("warnings")), 1);
        assert_eq!(found(&allow("dead_code, reason = \"no warnings\"")), 0);
    }

    #[test]
    fn switching_off_a_limit_in_an_included_file_is_found() {
        let code = format!("{}\nfn long() {{}}\n", allow("clippy::too_many_lines"));
        assert_eq!(found("crates/a/src/long.inc", &code), 1);
        assert_eq!(found("crates/a/src/long", &code), 1);
        assert_eq!(found("crates/a/src/long.inc", "fn long() {}\n"), 0);
    }

    #[test]
    fn a_second_clippy_toml_is_found() {
        assert_eq!(found("clippy.toml", "too-many-lines-threshold = 80"), 0);
        assert_eq!(found(".clippy.toml", ""), 1);
        assert_eq!(found("crates/a/clippy.toml", ""), 1);
        assert_eq!(found("crates/a/.clippy.toml", ""), 1);
    }

    #[test]
    fn another_place_for_clippy_toml_is_found() {
        let moved = "[env]\nCLIPPY_CONF_DIR = \"docs\"\n";
        assert_eq!(found(".cargo/config.toml", moved), 1);
        assert_eq!(found(".cargo/config", moved), 1);
        assert_eq!(found(".cargo/config.toml", "build.rustflags = [\"-Aclippy::too_many_lines\"]"), 1);
        assert_eq!(found(".cargo/config.toml", "[alias]\nlint = \"clippy --workspace\"\n"), 0);
        assert_eq!(found("docs/lints.md", moved), 0);
    }

    #[test]
    fn a_crate_without_the_lints_is_found() {
        let has_lints = |manifest: &str| has_lints(&toml::from_str(manifest).unwrap());
        assert!(has_lints("[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n"));
        assert!(has_lints("lints.workspace = true"));
        assert!(!has_lints("[package]\nname = \"a\"\n"));
        assert!(!has_lints("# [lints] workspace = true\n[lints.rust]\nunsafe_code = \"forbid\""));
    }

    #[test]
    fn a_workspace_without_the_two_lints_is_found() {
        let found = |lints: &str| {
            let manifest = format!("[workspace.lints.clippy]\n{lints}");
            workspace_without_limits(&toml::from_str(&manifest).unwrap()).len()
        };
        let both = "too_many_lines = \"warn\"\ncognitive_complexity = { level = \"deny\" }\n";
        assert_eq!(found(both), 0);
        assert_eq!(found(""), 2);
        assert_eq!(found("too_many_lines = \"warn\""), 1);
        assert_eq!(found("cognitive_complexity = \"warn\""), 1);
        assert_eq!(found(&both.replace("warn", "allow")), 1);
        assert_eq!(found(&both.replace("deny", "allow")), 1);
        assert_eq!(found(&format!("{both}pedantic = {{ level = \"allow\", priority = 1 }}")), 1);
        assert_eq!(found(&format!("{both}pedantic = \"warn\"")), 0);
        assert_eq!(workspace_without_limits(&toml::from_str("[workspace]").unwrap()).len(), 2);
    }
}
