//! Text and metadata of PDFs as the programs of Poppler read them.

use std::collections::HashSet;
use std::path::Path;
use std::process::Command;

use crate::files;

const PROGRAMS: [&str; 2] = ["pdftotext", "pdfinfo"];

pub struct Poppler {
    installed: Vec<&'static str>,
    /// Content of the files read so far.
    read: HashSet<Vec<u8>>,
}

/// What a program wrote about a PDF.
pub struct Text {
    pub program: &'static str,
    pub bytes: Vec<u8>,
}

impl Poppler {
    pub fn find() -> Self {
        let installed = PROGRAMS.into_iter().filter(|program| files::is_installed(program, "-v"));
        Self { installed: installed.collect(), read: HashSet::new() }
    }

    pub fn is_complete(&self) -> bool {
        self.installed.len() == PROGRAMS.len()
    }

    /// Reads a file with this content; nothing if it is no PDF.
    pub fn read_file(&mut self, path: &Path, bytes: &[u8]) -> Vec<Text> {
        if !is_pdf(bytes) {
            return Vec::new();
        }
        self.read.insert(bytes.to_vec());
        self.read_with_all(path)
    }

    /// Reads a PDF that is in no file; nothing if a file with the same content was read.
    pub fn read_bytes(&self, bytes: &[u8]) -> Result<Vec<Text>, String> {
        if !is_pdf(bytes) || self.installed.is_empty() || self.read.contains(bytes) {
            return Ok(Vec::new());
        }
        let path = std::env::temp_dir().join(format!("difftych-private-{}.pdf", std::process::id()));
        let written = std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()));
        let texts = written.map(|()| self.read_with_all(&path));
        // Also after a failure, since part of it may be there.
        let _ = std::fs::remove_file(&path);
        texts
    }

    fn read_with_all(&self, path: &Path) -> Vec<Text> {
        self.installed.iter().map(|program| Text { program, bytes: read_with(program, path) }).collect()
    }
}

fn is_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF")
}

/// A broken PDF has no text.
fn read_with(program: &str, path: &Path) -> Vec<u8> {
    let mut command = Command::new(program);
    command.arg(path);
    if program == "pdftotext" {
        command.arg("-");
    }
    command.output().map(|output| output.stdout).unwrap_or_default()
}
