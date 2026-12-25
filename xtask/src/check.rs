//! `cargo xtask check`: all checks and tests, each one run even when another failed.

use std::process::Command;

use crate::{files, imports, limits, private};

/// Version CI installs; another one may know other rules.
const DENY: &str = "0.22.3";

type Step = (&'static str, fn() -> Result<(), String>);

const STEPS: &[Step] = &[
    ("format", || cargo(&["fmt", "--all", "--check"])),
    ("lints", || {
        cargo(&["clippy", "--quiet", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"])
    }),
    ("limits", limits::run),
    ("imports", imports::run),
    ("licences", licences),
    ("private words", private::run),
    ("specs", specs),
    ("tests", || cargo(&["test", "--quiet", "--workspace", "--locked"])),
];

pub fn run() -> Result<(), String> {
    toolchain();
    let mut failed = Vec::new();
    for (name, step) in STEPS {
        println!("== {name}");
        if let Err(message) = step() {
            eprintln!("{message}");
            failed.push(*name);
        }
    }
    if failed.is_empty() {
        println!("all checks passed");
        return Ok(());
    }
    Err(format!("FAILED: {}", failed.join(", ")))
}

fn cargo(arguments: &[&str]) -> Result<(), String> {
    succeeds(Command::new("cargo").args(arguments))
}

fn succeeds(command: &mut Command) -> Result<(), String> {
    let status = command.status().map_err(|error| format!("{command:?}: {error}"))?;
    if status.success() { Ok(()) } else { Err(format!("{command:?}: {status}")) }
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
fn licences() -> Result<(), String> {
    if files::output("cargo", &["deny", "--version"]).is_err() {
        return Err(format!("cargo-deny is missing: cargo install cargo-deny --version {DENY} --locked"));
    }
    cargo(&["deny", "--log-level", "error", "check", "licenses", "bans", "sources"])
}

fn specs() -> Result<(), String> {
    if !files::is_installed("openspec", "--version") {
        println!("specs: not validated, OpenSpec is not installed (npm install -g @fission-ai/openspec)");
        return Ok(());
    }
    // Without this the program reports its use to its makers.
    let quiet = [("OPENSPEC_TELEMETRY", "0"), ("DO_NOT_TRACK", "1")];
    succeeds(Command::new("openspec").args(["validate", "--all", "--strict", "--no-interactive"]).envs(quiet))
}
