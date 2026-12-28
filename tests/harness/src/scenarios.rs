//! Ties the scenarios of the specs to their proof: a case, a test, or a line on the waiting list.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::case::{self, Loaded};
use crate::waiting::Waiting;

/// The name of a scenario: the capability and the heading.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub spec: String,
    pub scenario: String,
}

impl std::fmt::Display for Scenario {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.spec, self.scenario)
    }
}

/// All scenarios with the tests each one names (`file.rs::function`).
pub type Scenarios = BTreeMap<Scenario, BTreeSet<String>>;

const HEADING: &str = "#### Scenario:";
const TEST: &str = "- **TEST** `";

/// Reads the specs and the planned changes below `openspec`, without the archive.
pub fn read(openspec: &Path) -> Result<Scenarios, String> {
    let mut scenarios = Scenarios::new();
    for (spec, path) in spec_files(openspec)? {
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let found = parse(&spec, &text).map_err(|error| format!("{}: {error}", path.display()))?;
        // A change repeats the scenarios of a requirement it modifies.
        for (scenario, tests) in found {
            scenarios.entry(scenario).or_default().extend(tests);
        }
    }
    Ok(scenarios)
}

fn spec_files(openspec: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut roots = vec![openspec.join("specs")];
    let changes = folders(&openspec.join("changes"))?;
    roots.extend(changes.iter().filter(|(name, _)| name != "archive").map(|(_, path)| path.join("specs")));
    let mut files = Vec::new();
    for root in roots {
        let specs = folders(&root)?.into_iter().map(|(name, path)| (name, path.join("spec.md")));
        files.extend(specs.filter(|(_, path)| path.is_file()));
    }
    Ok(files)
}

/// The folders in `path` by name; none when it does not exist.
fn folders(path: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    if !path.is_dir() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let paths = entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir());
    let mut folders: Vec<_> = paths
        .map(|path| (path.file_name().unwrap_or_default().to_string_lossy().into_owned(), path))
        .collect();
    folders.sort();
    Ok(folders)
}

fn parse(spec: &str, text: &str) -> Result<Scenarios, String> {
    let mut scenarios = Scenarios::new();
    let mut current = None;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix(HEADING) {
            let scenario = Scenario { spec: spec.into(), scenario: name.trim().into() };
            if scenarios.insert(scenario.clone(), BTreeSet::new()).is_some() {
                return Err(format!("the scenario {:?} is there twice", scenario.scenario));
            }
            current = Some(scenario);
        } else if line.starts_with('#') {
            current = None;
        } else if let Some(rest) = line.strip_prefix(TEST) {
            let (name, _) = rest.split_once('`').ok_or_else(|| format!("cannot read {line:?}"))?;
            let tests = current.as_ref().and_then(|current| scenarios.get_mut(current));
            tests.ok_or_else(|| format!("{line:?} belongs to no scenario"))?.insert(name.into());
        }
    }
    Ok(scenarios)
}

/// `check` on the specs, cases and tests of a repository.
pub fn check_repository(root: &Path) -> Result<Vec<String>, String> {
    let scenarios = read(&root.join("openspec"))?;
    if scenarios.is_empty() {
        return Err("no scenarios found below openspec/".into());
    }
    let waiting = Waiting::read(&root.join("tests/waiting.toml"))?;
    let mut cases = BTreeMap::new();
    for (id, folder) in case::folders(&root.join("tests/cases"))? {
        cases.insert(id, Loaded::read(&folder)?.case.scenarios());
    }
    Ok(check(&scenarios, &cases, &waiting, |name| test_exists(root, name)))
}

/// Every scenario needs exactly one kind of proof, and everything that names one must be right.
/// `cases` holds the scenarios each case names; `test_exists` looks up a `file.rs::function`.
pub fn check(
    scenarios: &Scenarios,
    cases: &BTreeMap<String, Vec<Scenario>>,
    waiting: &Waiting,
    test_exists: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut failures = Vec::new();
    for (id, named) in cases {
        let unknown = named.iter().filter(|scenario| !scenarios.contains_key(scenario));
        failures
            .extend(unknown.map(|scenario| format!("case {id} names a scenario no spec has: {scenario}")));
    }
    for id in waiting.cases.keys().filter(|id| !cases.contains_key(*id)) {
        failures.push(format!("tests/waiting.toml lists the case {id}, which does not exist"));
    }
    let names: BTreeSet<String> = scenarios.keys().map(Scenario::to_string).collect();
    for name in waiting.scenarios.keys().filter(|name| !names.contains(*name)) {
        failures.push(format!("tests/waiting.toml lists a scenario no spec has: {name}"));
    }
    for (scenario, tests) in scenarios {
        let missing = tests.iter().filter(|test| !test_exists(test));
        failures.extend(missing.map(|test| format!("{scenario} names a test that does not exist: {test}")));
        let proven = !tests.is_empty() || cases.values().any(|named| named.contains(scenario));
        match (proven, waiting.scenarios.contains_key(&scenario.to_string())) {
            (false, false) => {
                failures.push(format!("{scenario} has no case, names no test and is not waiting for one"))
            }
            (true, true) => {
                failures.push(format!("{scenario} has a proof now, take it off tests/waiting.toml"))
            }
            _ => {}
        }
    }
    failures
}

/// Whether `file.rs::function` is a function in the repository marked as a test.
pub fn test_exists(repository: &Path, name: &str) -> bool {
    let Some((file, function)) = name.rsplit_once("::") else { return false };
    let Ok(text) = std::fs::read_to_string(repository.join(file)) else { return false };
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let start = format!("fn {function}(");
    let marked = |at: usize| {
        lines[..at].iter().rev().take_while(|line| line.starts_with("#[")).any(|line| *line == "#[test]")
    };
    lines.iter().enumerate().any(|(at, line)| line.starts_with(&start) && marked(at))
}
