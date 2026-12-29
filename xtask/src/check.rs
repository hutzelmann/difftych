//! `cargo xtask check`: all checks and tests, each one run even when another failed.

use std::process::Command;

use crate::{files, imports, licences, limits, private, speed};

/// Version CI installs; another one may know other rules.
const DENY: &str = "0.22.3";

/// A name and what it runs.
pub type Step<'a> = (&'static str, Box<dyn Fn() -> Result<(), String> + 'a>);

pub fn run() -> Result<(), String> {
    toolchain();
    all(&[
        ("format", Box::new(format)),
        ("lints", Box::new(lints)),
        ("limits", Box::new(limits::run)),
        ("imports", Box::new(imports::run)),
        ("licences", Box::new(allowed)),
        ("licence texts", Box::new(licences::check)),
        ("private words", Box::new(private::run)),
        ("specs", Box::new(specs)),
        ("tests", Box::new(|| cargo(&["test", "--quiet", "--workspace", "--locked"]))),
        ("speed", Box::new(speed::run)),
    ])?;
    println!("all checks passed");
    Ok(())
}

pub fn all(steps: &[Step]) -> Result<(), String> {
    let mut failed = Vec::new();
    for (name, step) in steps {
        println!("== {name}");
        if let Err(message) = step() {
            eprintln!("{message}");
            failed.push(*name);
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(format!("FAILED: {}", failed.join(", "))) }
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

pub fn specs() -> Result<(), String> {
    if !files::is_installed("openspec", "--version") {
        println!("specs: not validated, OpenSpec is not installed (npm install -g @fission-ai/openspec)");
        return Ok(());
    }
    // Without this the program reports its use to its makers.
    let quiet = [("OPENSPEC_TELEMETRY", "0"), ("DO_NOT_TRACK", "1")];
    files::succeeds(
        Command::new("openspec").args(["validate", "--all", "--strict", "--no-interactive"]).envs(quiet),
    )
}
