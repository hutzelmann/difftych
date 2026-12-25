//! `tests/waiting.toml`: cases that do not pass yet and scenarios without a proof, by name and
//! with a reason. What is not listed must work.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Waiting {
    /// Case id to reason.
    pub cases: BTreeMap<String, String>,
    /// "spec: scenario" to reason.
    pub scenarios: BTreeMap<String, String>,
}

impl Waiting {
    pub fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let waiting: Self = toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut all = waiting.cases.iter().chain(&waiting.scenarios);
        match all.find(|(_, reason)| reason.trim().is_empty()) {
            Some((name, _)) => Err(format!("{}: {name} has no reason", path.display())),
            None => Ok(waiting),
        }
    }
}

/// Turns what became of a case into what the suite reports: a listed case must still fail.
pub fn verdict(id: &str, waiting: &Waiting, result: Result<(), String>) -> Result<(), String> {
    match (waiting.cases.get(id), result) {
        (Some(_), Ok(())) => Err("passes now, take it off the list in tests/waiting.toml".into()),
        (Some(_), Err(_)) => Ok(()),
        (None, result) => result,
    }
}

#[cfg(test)]
mod tests {
    use super::{Waiting, verdict};

    #[test]
    fn a_listed_case_must_fail_and_any_other_must_pass() {
        let waiting = Waiting { cases: [("A1".into(), "why".into())].into(), ..Waiting::default() };
        let failed = || Err("wrong level".to_owned());
        assert!(verdict("A1", &waiting, failed()).is_ok());
        assert!(verdict("A1", &waiting, Ok(())).is_err());
        assert!(verdict("A2", &waiting, failed()).is_err());
        assert!(verdict("A2", &waiting, Ok(())).is_ok());
    }
}
