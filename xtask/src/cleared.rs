//! Contents in which nothing was found. The history only grows, so searching all of it again with the
//! same words by the same program finds nothing new.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The file with the ids git gives the contents, below a line that says what searched them.
pub struct Cleared {
    path: PathBuf,
    searcher: String,
    ids: BTreeSet<String>,
}

impl Cleared {
    /// What the same `searcher` left there; nothing when the words or the program were others.
    pub fn read(path: &Path, searcher: &str) -> Self {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut lines = text.lines();
        let is_same = lines.next() == Some(searcher);
        let ids = lines.filter(|_| is_same).map(ToOwned::to_owned).collect();
        Self { path: path.into(), searcher: searcher.into(), ids }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    pub fn add(&mut self, id: &str) {
        self.ids.insert(id.into());
    }

    /// Without the file all is searched again, so a failure does no harm. A second program may write at
    /// the same time, so the file takes its place as a whole.
    pub fn write(&self) {
        let ids: Vec<&str> = self.ids.iter().map(String::as_str).collect();
        let part = self.path.with_extension(std::process::id().to_string());
        let text = format!("{}\n{}\n", self.searcher, ids.join("\n"));
        if std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &self.path)).is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Cleared;

    #[test]
    fn only_the_same_searcher_is_believed() {
        let path = std::env::temp_dir().join(format!("difftych-cleared-{}.txt", std::process::id()));
        assert!(!Cleared::read(&path, "one").contains("a"));
        let mut cleared = Cleared::read(&path, "one");
        cleared.add("a");
        cleared.write();
        let (same, other) = (Cleared::read(&path, "one"), Cleared::read(&path, "other"));
        std::fs::remove_file(&path).unwrap();
        assert!(same.contains("a") && !same.contains("b"));
        assert!(!other.contains("a"));
    }
}
