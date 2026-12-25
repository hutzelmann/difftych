//! Helpers for the cases of tests/cases: list them, build their PDFs, note where their words stand.

use std::path::Path;
use std::process::Command;

use clap::Subcommand;
use difftych_harness::case::{Case, Loaded, folders};
use difftych_harness::geometry::Rect;
use difftych_harness::waiting::Waiting;
use difftych_harness::words::{self, Word};
use roxmltree::{Document, Node};

use crate::files;

const CASES: &str = "tests/cases";

#[derive(Subcommand)]
pub enum Action {
    /// List all cases, the scenarios they prove and which do not pass yet
    List,
    /// Build the PDFs of a case from its source, then its word files
    Build { id: String },
    /// Write before.words and after.words of a case from its PDFs (needs mutool)
    Words { id: String },
}

pub fn run(action: &Action) -> Result<(), String> {
    match action {
        Action::List => list(),
        Action::Build { id } => build(id).and_then(|()| write_words(id)),
        Action::Words { id } => write_words(id),
    }
}

fn list() -> Result<(), String> {
    let waiting = Waiting::read(Path::new("tests/waiting.toml"))?;
    for (id, folder) in folders(Path::new(CASES))? {
        let scenarios: Vec<String> =
            Loaded::read(&folder)?.case.scenarios().iter().map(ToString::to_string).collect();
        let state =
            waiting.cases.get(&id).map_or("must pass".into(), |reason| format!("not yet passing: {reason}"));
        println!("{id}\t{}\t{state}", scenarios.join(" · "));
    }
    for (scenario, reason) in &waiting.scenarios {
        println!("no case\t{scenario}\t{reason}");
    }
    Ok(())
}

fn build(id: &str) -> Result<(), String> {
    let folder = Path::new(CASES).join(id);
    let case = Case::read(&folder)?;
    if let Some(command) = &case.build {
        return start(Command::new("sh").args(["-c", command]).current_dir(&folder));
    }
    let sources =
        case.source.iter().filter(|source| source.extension().is_some_and(|extension| extension == "tex"));
    for source in sources {
        let scratch = std::env::temp_dir().join(format!("difftych-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&scratch).map_err(|error| format!("{}: {error}", scratch.display()))?;
        let mut latex = Command::new("pdflatex");
        latex.args(["-interaction=batchmode", "-halt-on-error"]).arg("-output-directory").arg(&scratch);
        // Fixed dates and no file ID, so that building again gives the same bytes. Two runs settle
        // references.
        let name = source.file_stem().unwrap_or_default().to_string_lossy();
        latex
            .arg(format!("-jobname={name}"))
            .arg(format!(r"\pdftrailerid{{}}\input{{{}}}", source.display()));
        latex.stdout(std::process::Stdio::null());
        latex.env("SOURCE_DATE_EPOCH", "0").env("FORCE_SOURCE_DATE", "1").current_dir(&folder);
        start(&mut latex)?;
        start(&mut latex)?;
        let pdf = source.with_extension("pdf");
        let made = scratch.join(pdf.file_name().unwrap_or_default());
        std::fs::copy(&made, folder.join(&pdf)).map_err(|error| format!("{}: {error}", made.display()))?;
        std::fs::remove_dir_all(&scratch).map_err(|error| format!("{}: {error}", scratch.display()))?;
    }
    Ok(())
}

fn start(command: &mut Command) -> Result<(), String> {
    let status = command.status().map_err(|error| format!("{command:?}: {error}"))?;
    if status.success() { Ok(()) } else { Err(format!("{command:?}: {status}")) }
}

fn write_words(id: &str) -> Result<(), String> {
    let folder = Path::new(CASES).join(id);
    let case = Case::read(&folder)?;
    if case.fails.is_some() {
        println!("{id}: no word files, the comparison is meant to fail");
        return Ok(());
    }
    for file in [&case.files.before, &case.files.after] {
        let pdf = folder.join(file);
        let bytes = std::fs::read(&pdf).map_err(|error| format!("{}: {error}", pdf.display()))?;
        let name = pdf.to_string_lossy();
        // mutool refuses to draw a PDF without pages.
        let count = files::output("mutool", &["show", &name, "trailer/Root/Pages/Count"])?;
        let words = if count.trim_ascii() == b"0" {
            Vec::new()
        } else {
            let xml = files::output("mutool", &["draw", "-q", "-F", "stext", &name])?;
            read_words(&String::from_utf8_lossy(&xml))?
        };
        let target = pdf.with_extension("words");
        std::fs::write(&target, words::write(&bytes, &words))
            .map_err(|error| format!("{}: {error}", target.display()))?;
    }
    Ok(())
}

fn read_words(xml: &str) -> Result<Vec<Word>, String> {
    let xml = without_control_signs(xml);
    let document = Document::parse(&xml).map_err(|error| format!("mutool: {error}"))?;
    let named = |name: &'static str| move |node: &Node<'_, '_>| node.has_tag_name(name);
    let mut words = Vec::new();
    for (i, page) in document.descendants().filter(named("page")).enumerate() {
        for line in page.descendants().filter(named("line")) {
            let mut word: Option<Word> = None;
            for char in line.descendants().filter(named("char")) {
                let (text, rect) = glyph(char).ok_or("mutool: cannot read a glyph")?;
                if text.trim().is_empty() {
                    words.extend(word.take());
                    continue;
                }
                let word = word.get_or_insert_with(|| Word { page: i + 1, rect, text: String::new() });
                word.text.push_str(text);
                word.rect = Rect(
                    word.rect.0.min(rect.0),
                    word.rect.1.min(rect.1),
                    word.rect.2.max(rect.2),
                    word.rect.3.max(rect.3),
                );
            }
            words.extend(word);
        }
    }
    Ok(words)
}

/// Some fonts give their signs numbers below 32. mutool writes these as they are, but XML has no way
/// to name them. They draw circles and the like and are no words, so a space takes their place.
fn without_control_signs(xml: &str) -> String {
    let mut parts = xml.split("&#x");
    let mut clean = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let number = part.split(';').next().and_then(|hex| u32::from_str_radix(hex, 16).ok());
        match number {
            Some(number) if number < 32 && ![9, 10, 13].contains(&number) => {
                clean.push(' ');
                clean.push_str(part.split_once(';').map_or("", |(_, rest)| rest));
            }
            _ => {
                clean.push_str("&#x");
                clean.push_str(part);
            }
        }
    }
    clean
}

/// Text and box of a glyph. The box follows the baseline and the font size, not the font's own box.
fn glyph<'a>(char: Node<'a, '_>) -> Option<(&'a str, Rect)> {
    let number = |node: Node<'_, '_>, name: &str| node.attribute(name)?.parse::<f64>().ok();
    let corners: Vec<f64> =
        char.attribute("quad")?.split(' ').filter_map(|value| value.parse().ok()).collect();
    let [ulx, uly, urx, ury, llx, lly, lrx, lry] = corners.try_into().ok()?;
    let line = char.ancestors().find(|node| node.has_tag_name("line"))?;
    let rect = if line.attribute("dir").is_none_or(|dir| dir == "1 0") {
        let (size, y) = (number(char.parent()?, "size")?, number(char, "y")?);
        Rect(llx, 0.7f64.mul_add(-size, y), lrx, y)
    } else {
        let least = |values: [f64; 4]| values.into_iter().fold(f64::INFINITY, f64::min);
        let most = |values: [f64; 4]| values.into_iter().fold(f64::NEG_INFINITY, f64::max);
        Rect(
            least([ulx, urx, llx, lrx]),
            least([uly, ury, lly, lry]),
            most([ulx, urx, llx, lrx]),
            most([uly, ury, lly, lry]),
        )
    };
    Some((char.attribute("c")?, rect))
}

#[cfg(test)]
mod tests {
    use super::{read_words, without_control_signs};
    use difftych_harness::geometry::Rect;

    #[test]
    fn words_follow_the_baseline_and_the_font_size() {
        let char = |x: f64, c: &str| {
            format!(r#"<char quad="{x} -9 {0} -9 {x} 99 {0} 99" x="{x}" y="50" c="{c}"/>"#, x + 5.0)
        };
        let glyphs = [char(10.0, "o"), char(15.0, "n"), char(20.0, " "), char(25.0, "&lt;")].concat();
        let xml = format!(
            r#"<document><page><block><line dir="1 0"><font size="10">{glyphs}</font></line></block></page></document>"#
        );
        let words = read_words(&xml).unwrap();
        assert_eq!(words.iter().map(|word| &*word.text).collect::<Vec<_>>(), ["on", "<"]);
        assert_eq!(words[0].rect, Rect(10.0, 43.0, 20.0, 50.0));
    }

    #[test]
    fn signs_that_xml_does_not_know_are_no_words() {
        assert_eq!(without_control_signs("a&#x12;b&#x41;&#xa;&#xfffd;"), "a b&#x41;&#xa;&#xfffd;");
    }
}
