//! The files of the repository and the programs called on them.

use std::path::PathBuf;
use std::process::Command;

/// Output of a program; its message when it fails.
pub fn output(program: &str, arguments: &[&str]) -> Result<Vec<u8>, String> {
    let output =
        Command::new(program).args(arguments).output().map_err(|error| format!("{program}: {error}"))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(format!("{program} {}: {}", arguments.join(" "), String::from_utf8_lossy(&output.stderr).trim()))
}

/// Runs a program and shows what it writes.
pub fn succeeds(command: &mut Command) -> Result<(), String> {
    let status = command.status().map_err(|error| format!("{command:?}: {error}"))?;
    if status.success() { Ok(()) } else { Err(format!("{command:?}: {status}")) }
}

/// Whether the program can be started at all.
pub fn is_installed(program: &str, argument: &str) -> bool {
    Command::new(program).arg(argument).output().is_ok_and(|output| output.status.success())
}

/// Tracked and new files, without those git ignores.
pub fn of_repository() -> Result<Vec<PathBuf>, String> {
    let list = output("git", &["ls-files", "-co", "--exclude-standard", "-z"])?;
    let list = String::from_utf8_lossy(&list).into_owned();
    Ok(list
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .collect())
}
