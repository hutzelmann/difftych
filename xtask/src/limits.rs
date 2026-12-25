//! Holds files to the limits of limits.toml. Functions are held to theirs by clippy; here only
//! switching that off is refused.

use std::path::Path;

use regex::Regex;
use serde::Deserialize;

use crate::{files, report};

#[derive(Deserialize)]
struct Limits {
    source: usize,
    test: usize,
}

pub fn run() -> Result<(), String> {
    let text = std::fs::read_to_string("limits.toml").map_err(|error| format!("limits.toml: {error}"))?;
    let limits: Limits = toml::from_str(&text).map_err(|error| format!("limits.toml: {error}"))?;
    let mut violations = Vec::new();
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

fn check(path: &Path, text: &str, limits: &Limits) -> Vec<String> {
    let is_test =
        path.components().any(|part| part.as_os_str() == "tests") && !path.starts_with("tests/harness/src");
    let allowed = if is_test { limits.test } else { limits.source };
    let lines = text.lines().count();
    let mut violations = Vec::new();
    if lines > allowed {
        violations.push(format!("{}: {lines} lines, allowed {allowed}", path.display()));
    }
    let off = Regex::new(r"(allow|expect)\s*\([^)]*clippy::(too_many_lines|cognitive_complexity)");
    if off.is_ok_and(|off| off.is_match(text)) {
        violations.push(format!("{}: switches off a limit for functions", path.display()));
    }
    violations
}

#[cfg(test)]
mod tests {
    use super::{Limits, check};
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
        let line = format!("#[allow(clippy::{}, reason = \"long\")]", "too_many_lines");
        assert_eq!(check(Path::new("src/lib.rs"), &line, &LIMITS).len(), 1);
    }
}
