//! `cargo xtask answers`: all that a built program says and draws for every case, as files. Two systems
//! give the same answers when the folders made there are equal.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use difftych_harness::case::{Loaded, folders};

/// So many cases at once.
const THREADS: usize = 4;

/// Runs `program` on all cases. `to` must not be there yet, so that nothing old is taken for an answer.
pub fn write(program: &Path, to: &Path) -> Result<(), String> {
    let program = std::path::absolute(program).map_err(|error| format!("{}: {error}", program.display()))?;
    let to = std::path::absolute(to).map_err(|error| format!("{}: {error}", to.display()))?;
    std::fs::create_dir(&to).map_err(|error| format!("{}: {error}", to.display()))?;
    let cases: Vec<(String, PathBuf)> = folders(Path::new("tests/cases"))?.into_iter().collect();
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                while let Some((id, folder)) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(message) = answer(&program, folder, &to.join(id)) {
                        failed.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(message);
                    }
                }
            });
        }
    });
    println!("answers for {} cases are in {}", cases.len(), to.display());
    crate::report("No answers", &failed.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner))
}

fn answer(program: &Path, case: &Path, to: &Path) -> Result<(), String> {
    let loaded = Loaded::read(case)?;
    std::fs::create_dir_all(to).map_err(|error| format!("{}: {error}", to.display()))?;
    let files = [&loaded.before.pdf, &loaded.after.pdf];
    let run = |command: &str, more: &[&str]| {
        let output = Command::new(program)
            .arg(command)
            .args(&loaded.case.args)
            .args(files)
            .args(more)
            .output()
            .map_err(|error| format!("{}: {error}", program.display()))?;
        // The messages name the files as this system writes them.
        let mut said = String::from_utf8_lossy(&output.stderr).into_owned();
        for (file, name) in files.iter().zip(["before.pdf", "after.pdf"]) {
            said = said.replace(&file.display().to_string(), name);
        }
        let code = output.status.code().map_or("none".into(), |code| code.to_string());
        let write = |name: String, bytes: &[u8]| {
            let path = to.join(name);
            std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))
        };
        write(format!("{command}.json"), &output.stdout)?;
        write(format!("{command}.txt"), format!("exit code {code}\n{said}").as_bytes())
    };
    run("compare", &[])?;
    let pictures = to.join("pictures");
    run("pictures", &["--layout", "all", "--to", &pictures.to_string_lossy()])
}
