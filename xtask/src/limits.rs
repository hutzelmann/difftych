//! Holds files to the limits of limits.toml. Functions are held to theirs by clippy; here only
//! switching that off is refused, by an attribute or by a crate without the lints of the workspace.

use std::path::{Path, PathBuf};

use regex::Regex;
use serde::Deserialize;

use crate::{files, report};

#[derive(Deserialize)]
struct Limits {
    source: usize,
    test: usize,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
}

pub fn run() -> Result<(), String> {
    let text = std::fs::read_to_string("limits.toml").map_err(|error| format!("limits.toml: {error}"))?;
    let limits: Limits = toml::from_str(&text).map_err(|error| format!("limits.toml: {error}"))?;
    let mut violations = crates_without_lints()?;
    for path in files::of_repository()? {
        if path
            .extension()
            .is_some_and(|extension| ["rs", "py", "sh", "js"].iter().any(|code| extension == *code))
        {
            let text =
                std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            violations.extend(check(&path, &text, &limits));
        }
    }
    report("Limits broken, split the code", &violations)
}

fn crates_without_lints() -> Result<Vec<String>, String> {
    let json = files::output("cargo", &["metadata", "--format-version", "1", "--no-deps", "--locked"])?;
    let metadata: Metadata =
        serde_json::from_slice(&json).map_err(|error| format!("cargo metadata: {error}"))?;
    let mut violations = Vec::new();
    for Package { name, manifest_path } in metadata.packages {
        let manifest = std::fs::read_to_string(&manifest_path)
            .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
        if !has_lints(&manifest).map_err(|error| format!("{}: {error}", manifest_path.display()))? {
            violations.push(format!("{name}: its Cargo.toml lacks `[lints] workspace = true`"));
        }
    }
    Ok(violations)
}

fn has_lints(manifest: &str) -> Result<bool, toml::de::Error> {
    let manifest: toml::Table = toml::from_str(manifest)?;
    let lints = manifest.get("lints").and_then(|lints| lints.get("workspace"));
    Ok(lints.and_then(toml::Value::as_bool) == Some(true))
}

/// The two lints, the older name of one, and the groups that hold them or everything.
const OFF: &str = r#"(?x)\#\s*!?\s*\[ [^\]]* \b(allow|expect)\s*\( (
    [^\]]* \bclippy\s*::\s*(too_many_lines|cognitive_complexity|cyclomatic_complexity
        |all|cargo|complexity|correctness|nursery|pedantic|perf|restriction|style|suspicious)\b
    | ([^\]"]*[,\s])? warnings\b )"#;

fn check(path: &Path, text: &str, limits: &Limits) -> Vec<String> {
    let is_test =
        path.components().any(|part| part.as_os_str() == "tests") && !path.starts_with("tests/harness/src");
    let allowed = if is_test { limits.test } else { limits.source };
    let lines = text.lines().count();
    let mut violations = Vec::new();
    if lines > allowed {
        violations.push(format!("{}: {lines} lines, allowed {allowed}", path.display()));
    }
    if Regex::new(OFF).is_ok_and(|off| off.is_match(text)) {
        violations.push(format!("{}: switches off a limit for functions", path.display()));
    }
    violations
}

#[cfg(test)]
mod tests {
    use super::{Limits, check, has_lints};
    use std::path::Path;

    const LIMITS: Limits = Limits { source: 2, test: 3 };

    #[test]
    fn a_long_file_is_found() {
        let found = |path: &str, text: &str| check(Path::new(path), text, &LIMITS).len();
        assert_eq!(found("crates/a/src/lib.rs", "1\n2\n"), 0);
        assert_eq!(found("crates/a/src/lib.rs", "1\n2\n3\n"), 1);
        assert_eq!(found("crates/a/tests/a.rs", "1\n2\n3\n"), 0);
        assert_eq!(found("crates/a/tests/a.rs", "1\n2\n3\n4\n"), 1);
    }

    #[test]
    fn switching_off_a_limit_is_found() {
        let found = |attribute: &str| check(Path::new("src/lib.rs"), attribute, &LIMITS).len();
        // Put together here, so that the check does not find its own examples.
        let allow = |lints: &str| format!("#[{}({lints})]", "allow");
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
    fn a_crate_without_the_lints_is_found() {
        assert_eq!(has_lints("[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n"), Ok(true));
        assert_eq!(has_lints("lints.workspace = true"), Ok(true));
        assert_eq!(has_lints("[package]\nname = \"a\"\n"), Ok(false));
        assert_eq!(
            has_lints("# [lints] workspace = true\n[lints.rust]\nunsafe_code = \"forbid\""),
            Ok(false)
        );
    }
}
