//! `cargo xtask check`: all checks and tests, each one run even when another failed.

use std::process::Command;

use crate::{files, imports, licences, limits, private, speed};

/// Version CI installs; another one may know other rules.
const DENY: &str = "0.22.3";

/// How a step without a failure ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    Passed,
    /// It did not look, or not at everything, for this reason.
    Skipped(String),
}

/// A name and what it runs.
pub type Step<'a> = (&'static str, Box<dyn Fn() -> Result<Done, String> + 'a>);

/// A step that never skips anything.
pub fn step<'a>(name: &'static str, run: impl Fn() -> Result<(), String> + 'a) -> Step<'a> {
    (name, Box::new(move || run().map(|()| Done::Passed)))
}

pub fn run() -> Result<(), String> {
    toolchain();
    all(&[
        step("format", format),
        step("lints", lints),
        step("limits", limits::run),
        step("imports", imports::run),
        step("licences", allowed),
        step("licence texts", licences::check),
        ("private words", Box::new(private::run)),
        ("specs", Box::new(specs)),
        step("tests", || cargo(&["test", "--quiet", "--workspace", "--locked"])),
        ("speed", Box::new(speed::run)),
    ])
}

pub fn all(steps: &[Step]) -> Result<(), String> {
    let (mut failed, mut skipped) = (Vec::new(), Vec::new());
    for (name, step) in steps {
        println!("== {name}");
        match step() {
            Ok(Done::Passed) => {}
            Ok(Done::Skipped(reason)) => {
                println!("SKIPPED: {reason}");
                skipped.push(format!("{name}: {reason}"));
            }
            Err(message) => {
                eprintln!("{message}");
                failed.push(*name);
            }
        }
    }
    println!("{}", summary(&skipped, steps.len(), failed.is_empty()));
    if failed.is_empty() { Ok(()) } else { Err(format!("FAILED: {}", failed.join(", "))) }
}

/// What was skipped stands at the end, where nobody misses it.
fn summary(skipped: &[String], steps: usize, passed: bool) -> String {
    let mut lines: Vec<String> = skipped.iter().map(|one| format!("SKIPPED {one}")).collect();
    if passed {
        lines.push(format!("{} of {steps} checks passed", steps - skipped.len()));
    }
    lines.join("\n")
}

pub fn format() -> Result<(), String> {
    cargo(&["fmt", "--all", "--check"])
}

pub fn lints() -> Result<(), String> {
    cargo(&["clippy", "--quiet", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"])
}

fn cargo(arguments: &[&str]) -> Result<(), String> {
    files::succeeds(Command::new("cargo").args(arguments))
}

/// rustup obeys rust-toolchain.toml; a Rust from a package manager does not, so say so.
fn toolchain() {
    let pinned = std::fs::read_to_string("rust-toolchain.toml").unwrap_or_default();
    let pinned =
        pinned.lines().find_map(|line| line.strip_prefix("channel = ")).unwrap_or_default().trim_matches('"');
    let used = files::output("rustc", &["--version"]).unwrap_or_default();
    let used = String::from_utf8_lossy(&used);
    if used.split_whitespace().nth(1) != Some(pinned) {
        println!("note: rust-toolchain.toml pins Rust {pinned}, this is {}", used.trim());
    }
}

/// Licences, banned crates and sources. Security advisories need the network and change by
/// themselves, so only CI looks at them.
fn allowed() -> Result<(), String> {
    if files::output("cargo", &["deny", "--version"]).is_err() {
        return Err(format!("cargo-deny is missing: cargo install cargo-deny --version {DENY} --locked"));
    }
    cargo(&["deny", "--log-level", "error", "check", "licenses", "bans", "sources"])
}

pub fn specs() -> Result<Done, String> {
    if !files::is_installed("openspec", "--version") {
        let reason = "OpenSpec is not installed (npm install -g @fission-ai/openspec)";
        return Ok(Done::Skipped(reason.into()));
    }
    // Without this the program reports its use to its makers.
    let quiet = [("OPENSPEC_TELEMETRY", "0"), ("DO_NOT_TRACK", "1")];
    files::succeeds(
        Command::new("openspec").args(["validate", "--all", "--strict", "--no-interactive"]).envs(quiet),
    )?;
    Ok(Done::Passed)
}

#[cfg(test)]
mod tests {
    use super::summary;

    #[test]
    fn a_skipped_check_does_not_pass() {
        assert_eq!(summary(&[], 2, true), "2 of 2 checks passed");
        let skipped = ["private words: no list".to_owned()];
        assert_eq!(summary(&skipped, 2, true), "SKIPPED private words: no list\n1 of 2 checks passed");
        assert_eq!(summary(&skipped, 2, false), "SKIPPED private words: no list");
    }
}
