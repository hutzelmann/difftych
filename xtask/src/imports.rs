//! Which crate may use which, so that the comparison stays free of any PDF library.
//!
//! A new dependency needs a line here. That is on purpose: it is a decision, not a detail.

use std::path::Path;

use regex::Regex;
use serde::Deserialize;

use crate::{engine, files, report};

/// Every crate of the workspace with everything it may depend on, tests included.
const RULES: &[(&str, &[&str])] = &[
    ("difftych-model", &["cpu-time"]),
    ("difftych-hayro", &["cpu-time", "difftych-model", "flate2", "hayro", "hayro-interpret", "hayro-syntax"]),
    ("difftych-core", &["cpu-time", "difftych-model", "serde"]),
    ("difftych-light", &["difftych-model", "png"]),
    (
        "difftych-cli",
        &[
            "clap",
            "cpu-time",
            "difftych-core",
            "difftych-harness",
            "difftych-hayro",
            "difftych-light",
            "difftych-model",
            "image-webp",
            "libtest-mimic",
            "memory-stats",
            "png",
            "serde",
            "serde_json",
            "sha2",
        ],
    ),
    ("difftych-harness", &["serde", "serde_json", "sha2", "toml"]),
    (
        "xtask",
        &["clap", "difftych-harness", "flate2", "regex", "roxmltree", "serde", "serde_json", "syn", "toml"],
    ),
];

/// The only crate that may know hayro.
const ENGINE: &str = "difftych-hayro";

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    req: String,
}

pub fn run() -> Result<(), String> {
    let json = files::output("cargo", &["metadata", "--format-version", "1", "--no-deps", "--locked"])?;
    let mut violations = check(&json, RULES)?;
    let mut sources = Vec::new();
    for path in files::of_repository()? {
        if path.extension().is_some_and(|extension| extension == "rs") {
            let text =
                std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            violations.extend(check_source(&path, &text)?);
            if path.starts_with(format!("crates/{ENGINE}/src")) {
                sources.push((path, text));
            }
        }
    }
    violations.extend(engine::check(&sources)?);
    report("Crates use what they may not (xtask/src/imports.rs)", &violations)
}

fn check(metadata: &[u8], rules: &[(&str, &[&str])]) -> Result<Vec<String>, String> {
    let metadata: Metadata =
        serde_json::from_slice(metadata).map_err(|error| format!("cargo metadata: {error}"))?;
    let mut violations = Vec::new();
    for package in &metadata.packages {
        let Some((_, allowed)) = rules.iter().find(|(name, _)| *name == package.name) else {
            violations.push(format!("{} has no rule", package.name));
            continue;
        };
        for Dependency { name, req } in &package.dependencies {
            if !allowed.contains(&name.as_str()) {
                violations.push(format!("{} may not use {name}", package.name));
            }
            if name.starts_with("hayro") && !req.starts_with('=') {
                violations.push(format!("{} must pin {name} exactly, not {req}", package.name));
            }
        }
    }
    Ok(violations)
}

/// Outside its crate hayro must not be named at all; what its crate shows, `engine` checks.
fn check_source(path: &Path, text: &str) -> Result<Vec<String>, String> {
    if path.starts_with(format!("crates/{ENGINE}")) {
        return Ok(Vec::new());
    }
    let pattern = Regex::new(r"^\s*[^/\s].*\bhayro(_\w+)?::|^\s*(use|extern crate)\s+hayro")
        .map_err(|error| error.to_string())?;
    let found = text.lines().enumerate().filter(|(_, line)| pattern.is_match(line));
    Ok(found
        .map(|(i, line)| {
            format!("{}:{}: hayro shows outside {ENGINE}: {}", path.display(), i + 1, line.trim())
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{RULES, check, check_source};
    use std::path::Path;

    fn found(package: &str, dependency: &str, req: &str) -> usize {
        let json = format!(
            r#"{{"packages": [{{"name": "{package}", "dependencies": [{{"name": "{dependency}", "req": "{req}"}}]}}]}}"#
        );
        check(json.as_bytes(), RULES).unwrap().len()
    }

    #[test]
    fn a_forbidden_dependency_is_found() {
        assert_eq!(found("difftych-core", "difftych-model", "*"), 0);
        assert_eq!(found("difftych-core", "hayro", "=0.10.0"), 1);
        assert_eq!(found("difftych-model", "difftych-core", "*"), 1);
        assert_eq!(found("difftych-new", "serde", "^1"), 1);
    }

    #[test]
    fn hayro_must_be_pinned_exactly() {
        assert_eq!(found("difftych-hayro", "hayro", "=0.10.0"), 0);
        assert_eq!(found("difftych-hayro", "hayro", "^0.10.0"), 1);
    }

    #[test]
    fn hayro_must_not_be_named_elsewhere() {
        let engine = Path::new("crates/difftych-hayro/src/lib.rs");
        let core = Path::new("crates/difftych-core/src/lib.rs");
        let name = "hayro_syntax";
        assert_eq!(check_source(engine, &format!("use {name}::Pdf;")).unwrap().len(), 0);
        assert_eq!(check_source(core, &format!("use {name}::Pdf;")).unwrap().len(), 1);
        assert_eq!(check_source(core, "use difftych_hayro::page_count;").unwrap().len(), 0);
    }
}
