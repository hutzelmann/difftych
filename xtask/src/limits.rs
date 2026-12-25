//! Holds files to the limits of limits.toml, and sees that those for functions stay in force.

use std::path::Path;

use serde::Deserialize;

use crate::{files, lints, report};

#[derive(Deserialize)]
struct Limits {
    source: usize,
    test: usize,
}

pub fn run() -> Result<(), String> {
    let text = std::fs::read_to_string("limits.toml").map_err(|error| format!("limits.toml: {error}"))?;
    let limits: Limits = toml::from_str(&text).map_err(|error| format!("limits.toml: {error}"))?;
    let mut violations = lints::check_manifests()?;
    for path in files::of_repository()? {
        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let is_code = path
            .extension()
            .is_some_and(|extension| ["rs", "py", "sh", "js"].iter().any(|code| extension == *code));
        match String::from_utf8(bytes) {
            Ok(text) => {
                violations.extend(lints::check(&path, &text));
                if is_code {
                    violations.extend(too_long(&path, &text, &limits));
                }
            }
            Err(error) if is_code => return Err(format!("{}: {error}", path.display())),
            // Not text, so Rust cannot include it as code either.
            Err(_) => {}
        }
    }
    report("Limits broken, split the code", &violations)
}

fn too_long(path: &Path, text: &str, limits: &Limits) -> Option<String> {
    let is_test =
        path.components().any(|part| part.as_os_str() == "tests") && !path.starts_with("tests/harness/src");
    let allowed = if is_test { limits.test } else { limits.source };
    let lines = text.lines().count();
    (lines > allowed).then(|| format!("{}: {lines} lines, allowed {allowed}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{Limits, too_long};
    use std::path::Path;

    const LIMITS: Limits = Limits { source: 2, test: 3 };

    #[test]
    fn a_long_file_is_found() {
        let found = |path: &str, text: &str| too_long(Path::new(path), text, &LIMITS).is_some();
        assert!(!found("crates/a/src/lib.rs", "1\n2\n"));
        assert!(found("crates/a/src/lib.rs", "1\n2\n3\n"));
        assert!(!found("crates/a/tests/a.rs", "1\n2\n3\n"));
        assert!(found("crates/a/tests/a.rs", "1\n2\n3\n4\n"));
    }
}
