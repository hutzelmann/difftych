//! Does the work in a process of its own, so that whatever a broken PDF does to it, the caller gets
//! an exit code and a message.
//!
//! A panic can be caught and a limit can be watched. But when no memory is left, or a stack is full,
//! the system ends the process at once. Then this one is still there to say so.

use std::process::{Command, ExitCode};

/// Set for the process that does the work, to the number of the one that waits for it.
const WAITS: &str = "DIFFTYCH_WAITS";

/// Whether this is the process that does the work.
pub fn is_worker() -> bool {
    std::env::var(WAITS).is_ok_and(|waits| Some(waits) == parent())
}

/// Whether the process that waits for this one is gone. The caller ended it, so nobody wants the
/// answer any more.
pub fn is_left_alone() -> bool {
    std::env::var(WAITS).is_ok_and(|waits| parent().is_some_and(|parent| parent != waits))
}

/// Calls this program once more with the same arguments and waits for it. `None` when that cannot be
/// done, as where a program may start no other one.
pub fn work() -> Option<Result<ExitCode, String>> {
    let mut worker = Command::new(std::env::current_exe().ok()?);
    worker.args(std::env::args_os().skip(1)).env(WAITS, std::process::id().to_string());
    let ended = worker.status().ok()?;
    let code = ended.code().and_then(|code| u8::try_from(code).ok()).filter(|code| *code <= 2);
    Some(code.map(ExitCode::from).ok_or_else(|| {
        format!("the work broke off ({ended}); a PDF may be broken or need more memory than there is")
    }))
}

#[cfg(unix)]
fn parent() -> Option<String> {
    Some(std::os::unix::process::parent_id().to_string())
}

/// Not known here, so the word of the variable is taken.
#[cfg(not(unix))]
fn parent() -> Option<String> {
    std::env::var(WAITS).ok()
}
