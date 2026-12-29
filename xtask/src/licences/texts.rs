//! The licence texts, each one once with all that stand under it.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use super::heading;

#[derive(Default)]
pub struct Texts(Vec<Text>);

struct Text {
    /// The words alone, since copies differ in line breaks.
    words: String,
    text: String,
    users: BTreeSet<String>,
}

impl Texts {
    /// The number of the text in `path`, which also stands for `user` from now on.
    pub fn add(&mut self, path: &Path, user: &str) -> Result<usize, String> {
        let text = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        self.add_text(&String::from_utf8_lossy(&text), user)
            .ok_or_else(|| format!("{}: no licence text", path.display()))
    }

    fn add_text(&mut self, text: &str, user: &str) -> Option<usize> {
        let text = plain(text);
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() {
            return None;
        }
        let at = self.0.iter().position(|known| known.words == words).unwrap_or(self.0.len());
        if at == self.0.len() {
            self.0.push(Text { words, text, users: BTreeSet::new() });
        }
        self.0[at].users.insert(user.to_owned());
        Some(at + 1)
    }

    pub fn written(&self) -> String {
        let mut written = String::new();
        for (at, Text { text, users, .. }) in self.0.iter().enumerate() {
            let users = users.iter().map(String::as_str).collect::<Vec<_>>().join("\n  ");
            written += &heading(&format!("Text {}, for:\n  {users}", at + 1));
            let _ = write!(written, "{text}\n\n");
        }
        written.truncate(written.trim_end().len());
        written + "\n"
    }
}

/// The text without marks of comments, blanks at the ends of lines and blank lines around it. Of a
/// file of data only the comment at its head counts, up to the second line of dashes.
fn plain(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}');
    let is_dashes = |line: &str| line.starts_with("# ---");
    let lines: Vec<&str> = if text.lines().next().is_some_and(is_dashes) {
        text.lines().skip(1).take_while(|line| !is_dashes(line)).collect()
    } else {
        text.lines().collect()
    };
    let mark = ["//", "#"].into_iter().find(|mark| {
        let mut filled = lines.iter().filter(|line| !line.trim().is_empty());
        filled.all(|line| line.starts_with(mark))
    });
    let lines = lines.iter().map(|line| {
        let line = mark.and_then(|mark| line.strip_prefix(mark)).unwrap_or(line);
        if mark.is_some() { line.strip_prefix(' ').unwrap_or(line) } else { line }.trim_end()
    });
    let text = lines.collect::<Vec<_>>().join("\n").replace('\u{c}', "");
    text.trim_matches('\n').to_owned()
}

/// The files with licences among the names of a folder. The long text of Apache-2.0 is left out if
/// `licence` leaves the choice and the text of another one is there.
pub fn chosen(names: Vec<String>, licence: &str) -> BTreeSet<String> {
    let starts =
        |name: &str, starts: &[&str]| starts.iter().any(|start| name.to_ascii_lowercase().starts_with(start));
    let is_licence = |name: &str| starts(name, &["license", "licence", "unlicense"]);
    let is_apache = |name: &str| name.to_ascii_lowercase().contains("apache");
    let licence = licence.replace('/', " OR ");
    // A bracket stays at its word, so that an AND outside of it is not taken for one beside the word.
    let words: Vec<&str> = licence.split_whitespace().collect();
    let is_choice = words.contains(&"OR")
        && !words.windows(2).any(|two| matches!(two, ["AND", "Apache-2.0"] | ["Apache-2.0", "AND"]));
    let has_other = names.iter().any(|name| is_licence(name) && !is_apache(name));
    let is_wanted = |name: &String| {
        (is_licence(name) || starts(name, &["copying", "copyright", "notice"]))
            && !(is_apache(name) && is_choice && has_other)
    };
    names.into_iter().filter(is_wanted).collect()
}

#[cfg(test)]
mod tests {
    use super::{Texts, chosen, plain};

    #[track_caller]
    fn chooses(names: &[&str], licence: &str, wanted: &[&str]) {
        let names = names.iter().map(ToString::to_string).collect();
        assert_eq!(chosen(names, licence).into_iter().collect::<Vec<_>>(), wanted, "{licence}");
    }

    #[test]
    fn apache_is_left_out_only_where_there_is_a_choice() {
        let both = ["LICENSE-APACHE", "LICENSE-MIT", "README.md", "src"];
        chooses(&both, "MIT OR Apache-2.0", &["LICENSE-MIT"]);
        chooses(&both, "MIT/Apache-2.0", &["LICENSE-MIT"]);
        chooses(&both, "MIT AND Apache-2.0", &["LICENSE-APACHE", "LICENSE-MIT"]);
        chooses(&["license-apache-2.0"], "MIT OR Apache-2.0", &["license-apache-2.0"]);
        chooses(&["LICENSE-APACHE", "NOTICE"], "MIT OR Apache-2.0", &["LICENSE-APACHE", "NOTICE"]);
        let three = ["LICENSE-APACHE", "LICENSE-MIT", "LICENSE-UNICODE"];
        chooses(&three, "(MIT OR Apache-2.0) AND Unicode-3.0", &["LICENSE-MIT", "LICENSE-UNICODE"]);
    }

    #[test]
    fn equal_texts_stand_once() {
        let mut texts = Texts::default();
        assert_eq!(texts.add_text("One\ntwo\n", "a 1"), Some(1));
        assert_eq!(texts.add_text("Three", "a 1"), Some(2));
        assert_eq!(texts.add_text("One two\r\n", "b 1"), Some(1));
        assert_eq!(texts.add_text(" \n", "b 1"), None);
        let written = texts.written();
        assert!(written.contains("Text 1, for:\n  a 1\n  b 1\n"), "{written}");
        assert!(written.ends_with("Three\n"), "{written}");
    }

    #[test]
    fn marks_of_comments_go_away() {
        assert_eq!(plain("// One\n//\n//   * two \n"), "One\n\n  * two");
        assert_eq!(plain("# ----\n# One\n# ----\n# Name: list\nA;0041\n"), "One");
        assert_eq!(plain("\nOne\n# two\n"), "One\n# two");
    }
}
