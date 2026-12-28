//! The check that ties scenarios to cases and tests: on this repository, and on planted mistakes.

use std::collections::BTreeMap;

use difftych_harness::repository;
use difftych_harness::scenarios::{self, Scenario, Scenarios};
use difftych_harness::waiting::Waiting;

#[test]
fn every_scenario_has_a_proof_and_every_case_a_scenario() {
    let failures = scenarios::check_repository(&repository()).unwrap();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn scenario(name: &str) -> Scenario {
    Scenario { spec: "levels".into(), scenario: name.into() }
}

fn planted(cases: &[(&str, &str)], waiting: Waiting) -> Vec<String> {
    let specs: Scenarios =
        [(scenario("One"), [].into()), (scenario("Two"), ["a.rs::there".to_owned()].into())].into();
    let cases: BTreeMap<_, _> =
        cases.iter().map(|(id, name)| (id.to_string(), vec![scenario(name)])).collect();
    scenarios::check(&specs, &cases, &waiting, |name| name == "a.rs::there")
}

fn waiting(cases: &[&str], scenarios: &[&str]) -> Waiting {
    let list = |names: &[&str]| names.iter().map(|name| (name.to_string(), "why".to_owned())).collect();
    Waiting { cases: list(cases), scenarios: list(scenarios) }
}

#[test]
fn a_case_or_a_line_on_the_list_is_enough() {
    assert_eq!(planted(&[("A1", "One")], waiting(&["A1"], &[])), Vec::<String>::new());
    assert_eq!(planted(&[], waiting(&[], &["levels: One"])), Vec::<String>::new());
}

#[test]
fn planted_mistakes_are_found() {
    let one = |cases: &[(&str, &str)], list: Waiting, text: &str| {
        let failures = planted(cases, list);
        assert!(failures.len() == 1 && failures[0].contains(text), "{failures:?}");
    };
    one(&[], waiting(&[], &[]), "has no case");
    one(&[("A1", "One"), ("A2", "Three")], waiting(&[], &[]), "case A2 names a scenario no spec has");
    one(&[("A1", "One")], waiting(&["A3"], &[]), "the case A3, which does not exist");
    one(&[("A1", "One")], waiting(&[], &["levels: One"]), "has a proof now");
    one(&[("A1", "One")], waiting(&[], &["levels: Three"]), "lists a scenario no spec has");
}

#[test]
fn only_a_real_test_counts() {
    let here = "tests/harness/tests/scenarios.rs";
    assert!(scenarios::test_exists(&repository(), &format!("{here}::only_a_real_test_counts")));
    assert!(!scenarios::test_exists(&repository(), &format!("{here}::planted")));
    assert!(!scenarios::test_exists(&repository(), &format!("{here}::nothing")));
    assert!(!scenarios::test_exists(&repository(), "tests/nowhere.rs::planted"));
}
