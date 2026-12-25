//! Runs every case of `tests/cases` through the program. A name on the command line picks cases:
//! `cargo test -p difftych-cli --test cases M25`. With WAITING=show the cases that do not pass
//! yet say what is wrong.

use std::path::Path;
use std::process::{Command, ExitCode};

use difftych_harness::case::{Loaded, folders};
use difftych_harness::check::{Answer, check};
use difftych_harness::repository;
use difftych_harness::waiting::{Waiting, verdict};
use libtest_mimic::{Arguments, Failed, Trial};

fn main() -> ExitCode {
    let root = repository();
    let lists = folders(&root.join("tests/cases"))
        .and_then(|cases| Ok((cases, Waiting::read(&root.join("tests/waiting.toml"))?)));
    let (cases, mut waiting) = match lists {
        Ok(lists) => lists,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    if std::env::var("WAITING").is_ok_and(|value| value == "show") {
        waiting.cases.clear();
    }
    let trials = cases.iter().map(|(id, folder)| trial(id, folder, &waiting)).collect();
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
}

fn trial(id: &str, folder: &Path, waiting: &Waiting) -> Trial {
    // A case that cannot be loaded is broken, whether it is on the list or not.
    let loaded = match Loaded::read(folder) {
        Ok(loaded) => loaded,
        Err(error) => return Trial::test(id, move || Err(Failed::from(error))),
    };
    let scenarios: Vec<String> = loaded.case.scenarios().iter().map(ToString::to_string).collect();
    let state = if waiting.cases.contains_key(id) { " (not yet passing)" } else { "" };
    let name = format!("{id} · {}{state}", scenarios.join(" · "));
    let (id, waiting) = (id.to_owned(), waiting.clone());
    Trial::test(name, move || verdict(&id, &waiting, check(&loaded, &compare(&loaded))).map_err(Failed::from))
}

fn compare(loaded: &Loaded) -> Answer {
    let output = Command::new(env!("CARGO_BIN_EXE_difftych"))
        .arg("compare")
        .args(&loaded.case.args)
        .args([&loaded.before.pdf, &loaded.after.pdf])
        .output()
        .map_err(|error| error.to_string())?;
    let message = || format!("{}: {}", output.status, String::from_utf8_lossy(&output.stderr));
    if output.status.success() { Ok(output.stdout.clone()) } else { Err(message()) }
}
