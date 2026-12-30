//! Looks for private words in all files, their earlier versions and their names, in commits with
//! author and committer, and in the names of branches and tags. The words stand only in
//! openspec/local.md, which git ignores.

use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use regex::bytes::Regex;
use serde::Deserialize;

use crate::check::Done;
use crate::cleared::Cleared;
use crate::poppler::{Poppler, Text};
use crate::{files, pdf, report};

const LIST: &str = "openspec/local.md";
const HEADING: &str = "## Private words";
/// Below it stands the one `Name <address>` that may be author and committer.
const AUTHOR: &str = "## Public author";
/// Below it stands the one address of this repository, let through where it stands as a whole.
const ADDRESS: &str = "## Public address";
/// Below it stands the one line of the licence that may hold a private word.
const HOLDER: &str = "## Public licence line";
/// The one file that line is let through in.
const LICENCE: &str = "LICENSE";

#[derive(Deserialize)]
struct Metadata {
    target_directory: PathBuf,
}

/// Everything there is.
pub fn run() -> Result<Done, String> {
    look(&files::of_repository()?, "--all")
}

/// These files and what was committed after `base`.
pub fn run_since(base: &str, paths: &[PathBuf]) -> Result<Done, String> {
    look(paths, &format!("{base}..HEAD"))
}

/// `commits` is what git calls them.
fn look(paths: &[PathBuf], commits: &str) -> Result<Done, String> {
    let Ok(list) = std::fs::read_to_string(LIST) else {
        return Ok(Done::Skipped(format!("nothing was searched, there is no {LIST} (see CONTRIBUTING.md)")));
    };
    let words = parse(&list).map_err(|error| format!("{LIST}: {error}"))?;
    let author = public_author(&list).map_err(|error| format!("{LIST}: {error}"))?;
    if Command::new("git")
        .args(["check-ignore", "-q", LIST])
        .status()
        .map_or(true, |status| !status.success())
    {
        return Err(format!("{LIST} must be ignored by git"));
    }
    let poppler = Poppler::find();
    let is_complete = poppler.is_complete();
    let metadata: Metadata = files::metadata()?;
    let place = metadata.target_directory.join("without-private-words");
    let cleared = Cleared::read(&place, &format!("{} {}", searcher()?, poppler.version()));
    let mut contents = Contents { words: &words, poppler, cleared, seen: HashSet::new() };
    let mut violations = search_files(&mut contents, paths)?;
    violations.extend(search_history(&mut contents, author, ".git", commits)?);
    violations.extend(search_refs(&words, author)?);
    contents.cleared.write();
    violations.sort();
    violations.dedup();
    report("Private words found", &violations)?;
    if is_complete {
        return Ok(Done::Passed);
    }
    Ok(Done::Skipped("text of PDFs read in part only, pdftotext or pdfinfo (Poppler) is missing".into()))
}

/// Names this program and the list of words: with another of the two the search may find more.
fn searcher() -> Result<String, String> {
    let program = std::env::current_exe().map_err(|error| format!("this program: {error}"))?;
    Ok(ids(&[program, LIST.into()])?.join(" "))
}

/// What git calls the content of these files.
fn ids(paths: &[PathBuf]) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    // A command line holds only so many names.
    for some in paths.chunks(500) {
        let mut arguments = vec!["hash-object", "--no-filters", "--"];
        let names: Vec<_> = some.iter().map(|path| path.to_string_lossy()).collect();
        arguments.extend(names.iter().map(AsRef::as_ref));
        let output = files::output("git", &arguments)?;
        ids.extend(String::from_utf8_lossy(&output).lines().map(ToOwned::to_owned));
    }
    if ids.len() == paths.len() { Ok(ids) } else { Err("git hash-object: not one id for each file".into()) }
}

/// Searches each content once, wherever it stands.
struct Contents<'a> {
    words: &'a Words,
    poppler: Poppler,
    /// Searched by an earlier run, without a find.
    cleared: Cleared,
    /// Searched by this run.
    seen: HashSet<String>,
}

impl Contents<'_> {
    fn is_done(&self, id: &str) -> bool {
        self.seen.contains(id) || self.cleared.contains(id)
    }

    /// `is_licence` says that this content stands in the licence and nowhere else.
    fn search(
        &mut self,
        id: &str,
        place: &str,
        bytes: &[u8],
        texts: &[Text],
        is_licence: bool,
    ) -> Vec<String> {
        // Not remembered: in another file the same content must be searched again.
        if let Some(rest) = is_licence.then(|| without_licence_line(self.words, bytes)).flatten() {
            return search(self.words, place, &rest);
        }
        let mut violations = search(self.words, place, bytes);
        violations.extend(search_texts(self.words, place, texts));
        self.seen.insert(id.into());
        if violations.is_empty() {
            self.cleared.add(id);
        }
        violations
    }
}

/// The licence with its public line left empty, if it has that line; a second one stays.
fn without_licence_line(words: &Words, bytes: &[u8]) -> Option<Vec<u8>> {
    let public = words.licence_line.as_deref()?.as_bytes();
    let mut lines: Vec<&[u8]> = bytes.split(|byte| *byte == b'\n').collect();
    *lines.iter_mut().find(|line| **line == public)? = b"";
    Some(lines.join(&b'\n'))
}

/// The list items below a heading.
fn items<'a>(list: &'a str, heading: &str) -> impl Iterator<Item = &'a str> {
    let lines = list.lines().skip_while(move |line| line.trim() != heading).skip(1);
    let lines = lines.take_while(|line| !line.starts_with("## "));
    lines.filter_map(|line| line.strip_prefix("- ")).map(str::trim)
}

/// The author who is public anyway; more than one would hide a mistake.
fn public_author(list: &str) -> Result<Option<&str>, String> {
    let mut items = items(list, AUTHOR);
    let author = items.next();
    if items.next().is_some() { Err(format!("more than one below {AUTHOR:?}")) } else { Ok(author) }
}

struct Words {
    patterns: Vec<Regex>,
    /// The address of this repository, which may hold a private word.
    address: Option<Regex>,
    /// The line of the licence that names its holder.
    licence_line: Option<String>,
}

/// The private words: a word or phrase, or a pattern between slashes.
fn parse(list: &str) -> Result<Words, String> {
    let patterns: Vec<Regex> = items(list, HEADING).map(pattern).collect::<Result<_, _>>()?;
    if patterns.is_empty() {
        return Err(format!("no list below {HEADING:?}"));
    }
    let mut addresses = items(list, ADDRESS);
    let address = addresses.next();
    if addresses.next().is_some() {
        return Err(format!("more than one below {ADDRESS:?}"));
    }
    // A longer name behind it is another address.
    let address = address.map(|address| Regex::new(&format!(r"{}(?:[^\w-]|$)", regex::escape(address))));
    let mut lines = items(list, HOLDER);
    let licence_line = lines.next().map(ToOwned::to_owned);
    if lines.next().is_some() {
        return Err(format!("more than one below {HOLDER:?}"));
    }
    let address = address.transpose().map_err(|error| error.to_string())?;
    Ok(Words { patterns, address, licence_line })
}

fn pattern(item: &str) -> Result<Regex, String> {
    let pattern = match item.strip_prefix('/').and_then(|rest| rest.strip_suffix('/')) {
        Some(pattern) if !pattern.is_empty() => format!("(?i){pattern}"),
        // Whole words only; an underscore separates, as in names of files and functions.
        _ => format!(r"(?i)(?:^|[^\p{{L}}\p{{N}}]){}(?:[^\p{{L}}\p{{N}}]|$)", regex::escape(item)),
    };
    Regex::new(&pattern).map_err(|error| error.to_string())
}

fn search_files(contents: &mut Contents, paths: &[PathBuf]) -> Result<Vec<String>, String> {
    let mut violations = Vec::new();
    for (path, id) in paths.iter().zip(ids(paths)?) {
        let name = path.display().to_string();
        violations.extend(search(contents.words, &format!("name of {name}"), name.as_bytes()));
        if !contents.is_done(&id) {
            let bytes = std::fs::read(path).map_err(|error| format!("{name}: {error}"))?;
            let texts = contents.poppler.read_file(path, &bytes);
            let is_licence = path.as_os_str() == LICENCE;
            violations.extend(contents.search(&id, &name, &bytes, &texts, is_licence));
        }
    }
    Ok(violations)
}

fn search_texts(words: &Words, place: &str, texts: &[Text]) -> Vec<String> {
    let found =
        texts.iter().flat_map(|text| search(words, &format!("{place} ({})", text.program), &text.bytes));
    found.collect()
}

/// A commit: its name, author, committer and message, each from a new line.
fn search_commit(words: &Words, author: Option<&str>, commit: &[u8]) -> Vec<String> {
    let mut parts = commit.trim_ascii_start().splitn(4, |byte| *byte == b'\n');
    let mut part = || parts.next().unwrap_or_default();
    let name = String::from_utf8_lossy(part());
    let mut violations = search_person(words, author, &format!("author of commit {name}"), part());
    violations.extend(search_person(words, author, &format!("committer of commit {name}"), part()));
    violations.extend(search(words, &format!("message of commit {name}"), part()));
    violations
}

/// `Name <address>`; only the public author as a whole is let through.
fn search_person(words: &Words, author: Option<&str>, place: &str, person: &[u8]) -> Vec<String> {
    if author.is_some_and(|author| author.as_bytes() == person) {
        return Vec::new();
    }
    search(words, place, person)
}

/// A branch or tag: its name; of a tag with a message also who made it and the message.
fn search_ref(words: &Words, author: Option<&str>, reference: &[u8]) -> Vec<String> {
    let mut parts = reference.trim_ascii_start().splitn(3, |byte| *byte == b'\n');
    let mut part = || parts.next().unwrap_or_default();
    let (name, tagger, message) = (part(), part(), part());
    let place = String::from_utf8_lossy(name);
    let mut violations = search(words, &format!("name of {place}"), name);
    // Without a tagger the message is that of the commit, which is searched already.
    if !tagger.trim_ascii().is_empty() {
        violations.extend(search_person(words, author, &format!("tagger of {place}"), tagger));
        violations.extend(search(words, &format!("message of {place}"), message));
    }
    violations
}

fn search_refs(words: &Words, author: Option<&str>) -> Result<Vec<String>, String> {
    let format = "--format=%(refname)%0a%(taggername) %(taggeremail)%0a%(contents)%00";
    let refs = files::output("git", &["for-each-ref", format, "refs/heads", "refs/tags"])?;
    Ok(refs.split(|byte| *byte == 0).flat_map(|one| search_ref(words, author, one)).collect())
}

/// All versions of the files in these commits, and the commits. `folder` is the one of git.
fn search_history(
    contents: &mut Contents,
    author: Option<&str>,
    folder: &str,
    commits: &str,
) -> Result<Vec<String>, String> {
    let words = contents.words;
    let format = "--format=%h%n%an <%ae>%n%cn <%ce>%n%B%x00";
    let log = files::output("git", &["--git-dir", folder, "log", commits, format])?;
    let mut violations: Vec<String> =
        log.split(|byte| *byte == 0).flat_map(|commit| search_commit(words, author, commit)).collect();
    let objects = files::output("git", &["--git-dir", folder, "rev-list", "--objects", commits])?;
    let mut reader = Command::new("git")
        .args(["--git-dir", folder, "cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("git cat-file: {error}"))?;
    let (Some(mut to), Some(from)) = (reader.stdin.take(), reader.stdout.take()) else {
        return Err("git cat-file: no pipes".into());
    };
    let mut from = std::io::BufReader::new(from);
    for line in String::from_utf8_lossy(&objects).lines() {
        let (id, path) = line.split_once(' ').unwrap_or((line, ""));
        let place = format!("{path} in the history ({})", &id[..id.len().min(10)]);
        // A folder has a name too, and holds nothing else.
        violations.extend(search(words, &format!("name of {place}"), path.as_bytes()));
        if contents.is_done(id) {
            continue;
        }
        let (kind, bytes) =
            object(&mut to, &mut from, id).map_err(|error| format!("git cat-file {id}: {error}"))?;
        if kind == "blob" {
            let texts = contents.poppler.read_bytes(&bytes)?;
            // git names a content once, also when it stands in several files.
            let is_licence = path == LICENCE && stands_only_in_licence(folder, commits, id)?;
            violations.extend(contents.search(id, &place, &bytes, &texts, is_licence));
        }
    }
    drop(to);
    reader.wait().map_err(|error| format!("git cat-file: {error}"))?;
    Ok(violations)
}

/// Whether no commit has this content under another name than that of the licence.
fn stands_only_in_licence(folder: &str, commits: &str, id: &str) -> Result<bool, String> {
    let find = format!("--find-object={id}");
    let arguments =
        ["--git-dir", folder, "log", commits, "-m", "--no-renames", "--format=", "--name-only", &find];
    let names = files::output("git", &arguments)?;
    Ok(String::from_utf8_lossy(&names).lines().all(|name| name.is_empty() || name == LICENCE))
}

fn object(
    to: &mut impl Write,
    from: &mut impl std::io::BufRead,
    id: &str,
) -> Result<(String, Vec<u8>), String> {
    writeln!(to, "{id}").and_then(|()| to.flush()).map_err(|error| error.to_string())?;
    let mut head = String::new();
    from.read_line(&mut head).map_err(|error| error.to_string())?;
    let mut fields = head.split_whitespace().skip(1);
    let kind = fields.next().unwrap_or_default().to_owned();
    let size: usize =
        fields.next().and_then(|size| size.parse().ok()).ok_or_else(|| format!("answers {head:?}"))?;
    let mut bytes = vec![0; size + 1];
    from.read_exact(&mut bytes).map_err(|error| error.to_string())?;
    bytes.pop();
    Ok((kind, bytes))
}

/// Finds the words in a file; in a PDF also in packed streams and in two-byte text, but not in
/// the binary data of fonts and images.
fn search(words: &Words, place: &str, bytes: &[u8]) -> Vec<String> {
    if !bytes.starts_with(b"%PDF") {
        return search_plain(words, place, bytes);
    }
    let pdf = pdf::searched(bytes);
    let mut violations = search_wide(words, place, &pdf.plain);
    for stream in &pdf.unpacked {
        violations.extend(search_wide(words, &format!("{place} (packed)"), stream));
    }
    violations
}

/// Also finds text with two bytes a letter.
fn search_wide(words: &Words, place: &str, bytes: &[u8]) -> Vec<String> {
    let mut violations = search_plain(words, place, bytes);
    if bytes.contains(&0) {
        let narrow: Vec<u8> = bytes.iter().copied().filter(|byte| *byte != 0).collect();
        violations.extend(search_plain(words, place, &narrow));
        // Most hits stand in both.
        violations.sort();
        violations.dedup();
    }
    violations
}

fn search_plain(words: &Words, place: &str, bytes: &[u8]) -> Vec<String> {
    let public: Vec<_> = words.address.iter().flat_map(|address| address.find_iter(bytes)).collect();
    let is_public = |hit: &regex::bytes::Match| {
        public.iter().any(|address| address.start() <= hit.start() && hit.end() <= address.end())
    };
    let found = words.patterns.iter().filter_map(|word| word.find_iter(bytes).find(|hit| !is_public(hit)));
    let line = |at: usize| bytes[..at].iter().filter(|byte| **byte == b'\n').count() + 1;
    found
        .map(|hit| {
            format!("{place}:{}: {:?}", line(hit.start()), String::from_utf8_lossy(hit.as_bytes()).trim())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Contents, parse, public_author, search, search_commit, search_history, search_ref};
    use crate::cleared::Cleared;
    use crate::files::git;
    use crate::poppler::Poppler;
    use std::collections::HashSet;
    use std::io::Write;

    const LIST: &str = "# Local\n- not this\n\n## Private words\n\n- Secret Course\n- /Z\\d{4}-\\d+/\n\n## More\n- nor this\n";

    fn found(bytes: &[u8]) -> usize {
        search(&parse(LIST).unwrap(), "file", bytes).len()
    }

    #[test]
    fn only_the_list_below_the_heading_counts() {
        assert_eq!(parse(LIST).unwrap().patterns.len(), 2);
        assert!(parse("# Local\n- word\n").is_err());
        assert_eq!(found(b"not this, nor this"), 0);
    }

    #[test]
    fn planted_words_are_found() {
        assert_eq!(found(b"the secret course."), 1);
        assert_eq!(found(b"the secret courses"), 0);
        assert_eq!(found(b"see z1234-05"), 1);
    }

    #[test]
    fn only_the_public_address_as_a_whole_is_let_through() {
        let address = "https://example.org/z1234-5/tool";
        let list = format!("{LIST}## Public address\n\n- {address}\n");
        let words = parse(&list).unwrap();
        let found = |text: &str| search(&words, "file", text.as_bytes()).len();
        for text in [address, &format!("at {address}."), &format!("{address}/issues and {address}\n")] {
            assert_eq!(found(text), 0, "{text}");
        }
        for text in
            ["https://example.org/z1234-5/other", &format!("{address}-2"), &format!("{address} z1234-5")]
        {
            assert_eq!(found(text), 1, "{text}");
        }
        assert!(parse(&format!("{list}- https://example.org/more\n")).is_err());
    }

    #[test]
    fn a_word_in_an_author_field_is_found() {
        let author = Some("Z1234-5 <z1234-5@example.org>");
        let found = |commit: &str| search_commit(&parse(LIST).unwrap(), author, commit.as_bytes());
        let public = "Z1234-5 <z1234-5@example.org>";
        assert!(found(&format!("abc\n{public}\n{public}\nfix: a\n\nb\n")).is_empty());
        assert_eq!(found(&format!("abc\nSecret Course <a@example.org>\n{public}\nfix: a\n")).len(), 1);
        assert_eq!(found(&format!("abc\n{public}\nA <z1234-5@example.org>\nfix: a\n")).len(), 1);
        // The public author is let through in the fields only.
        assert_eq!(found(&format!("abc\n{public}\n{public}\nfix: by {public}\n")).len(), 1);
    }

    #[test]
    fn a_word_in_the_name_of_a_branch_or_tag_is_found() {
        let found = |one: &str| search_ref(&parse(LIST).unwrap(), None, one.as_bytes()).len();
        assert_eq!(found("refs/heads/main\n \nfix: a\n"), 0);
        assert_eq!(found("refs/heads/z1234-5\n \nfix: a\n"), 1);
        assert_eq!(found("refs/tags/z1234-5\n \nfix: a\n"), 1);
        assert_eq!(found("refs/tags/v1\nSecret Course <a@example.org>\nfirst\n"), 1);
        assert_eq!(found("refs/tags/v1\nA <a@example.org>\nfor the secret course\n"), 1);
    }

    #[test]
    fn only_one_author_is_public() {
        assert_eq!(public_author(LIST), Ok(None));
        assert_eq!(public_author("## Public author\n\n- A <a@b.c>\n"), Ok(Some("A <a@b.c>")));
        assert!(public_author("## Public author\n- A <a@b.c>\n- B <b@b.c>\n").is_err());
    }

    #[test]
    fn the_public_licence_line_is_let_through_in_the_licence_only() {
        let line = "Copyright (c) 2026 Z1234-5";
        let list = format!("{LIST}## Public licence line\n\n- {line}\n");
        assert!(parse(&format!("{list}- another\n")).is_err());
        let words = parse(&list).unwrap();
        let folder = std::env::temp_dir().join(format!("difftych-licence-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        git(&folder, &["init", "--quiet"]);
        let place = folder.join(".git").display().to_string();
        let hits = |name: &str, text: String| {
            std::fs::write(folder.join(name), text).unwrap();
            git(&folder, &["add", "."]);
            git(&folder, &["commit", "--quiet", "-m", "test: a"]);
            let cleared = Cleared::read(&folder.join("cleared"), "test");
            let poppler = Poppler::find();
            let mut contents = Contents { words: &words, poppler, cleared, seen: HashSet::new() };
            let hits = search_history(&mut contents, None, &place, "HEAD~..HEAD").unwrap();
            contents.cleared.write();
            hits.len()
        };
        git(&folder, &["commit", "--quiet", "--allow-empty", "-m", "test: first"]);
        assert_eq!(hits("LICENSE", format!("MIT\n\n{line}\n")), 0);
        for (name, text) in [
            ("COPY", format!("{line}\nMIT\n")),
            ("notes", line.to_owned()),
            ("LICENSE", format!("{line}\n{line}\n")),
            ("LICENSE", format!("{line} and others\n")),
            ("LICENSE", format!("{line}\nby z1234-5\n")),
        ] {
            assert_eq!(hits(name, text.clone()), 1, "{name}: {text}");
        }
        // Also in a commit that brings the licence and its copy at once.
        std::fs::write(folder.join("zz"), format!("{line}\n\n")).unwrap();
        assert_eq!(hits("LICENSE", format!("{line}\n\n")), 1);
        // What passed as the licence is searched again when it stands elsewhere.
        let cleared = Cleared::read(&folder.join("none"), "test");
        let poppler = Poppler::find();
        let mut contents = Contents { words: &words, poppler, cleared, seen: HashSet::new() };
        let mut found = |is_licence| contents.search("1", "f", line.as_bytes(), &[], is_licence).len();
        assert_eq!((found(true), found(false)), (0, 1));
        assert!(!contents.cleared.contains("1"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn packed(bytes: &[u8]) -> Vec<u8> {
        let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        packed.write_all(bytes).unwrap();
        packed.finish().unwrap()
    }

    fn pdf(dictionary: &str, data: &[u8]) -> Vec<u8> {
        let head = format!("%PDF-1.7\n1 0 obj\n<< {dictionary} >>\nstream\n");
        [head.as_bytes(), data, b"\nendstream\nendobj\n"].concat()
    }

    #[test]
    fn a_word_in_text_metadata_or_a_file_name_of_a_pdf_is_found() {
        for (dictionary, data) in [
            ("/Filter /FlateDecode", packed(b"(Secret Course) Tj")),
            ("/Type /Metadata /Subtype /XML", b"<dc:title>Secret Course</dc:title>".to_vec()),
            ("/Type /ObjStm /Filter /FlateDecode", packed(b"<< /Author (Secret Course) >>")),
            ("/Type /ObjStm /Filter /FlateDecode", packed(b"<< /F (z1234-5.tex) >>")),
            ("/Length1 90 /Length2 9 /Filter /FlateDecode", packed(b"%! /FullName (Secret Course) eexec")),
            ("/Subtype /Image /Filter /DCTDecode", b"\xff\xd8\xff\xfe\x00\x0fSecret Course".to_vec()),
        ] {
            assert_eq!(found(&pdf(dictionary, &data)), 1, "{dictionary}");
        }
        assert_eq!(found(b"%PDF-1.7\n1 0 obj\n<< /F (z1234-5.tex) >>\nendobj\n"), 1);
    }

    #[test]
    fn chance_bytes_in_a_font_or_an_image_are_left_out() {
        let chance = b"\x93\x07 z1234-5 \x02";
        let type1 = [b"%!PS\ncurrentfile eexec\n".as_slice(), chance].concat();
        for (dictionary, data) in [
            ("/Length1 24 /Length2 13 /Filter /FlateDecode", packed(&type1)),
            ("/Length1 13 /Filter /FlateDecode", packed(chance)),
            ("/Subtype /Type1C /Filter /FlateDecode", packed(chance)),
            ("/Subtype /Image /Filter /FlateDecode", packed(chance)),
            ("/Subtype/Image /Filter /DCTDecode", [b"\xff\xd8\xff\xda\x00\x02".as_slice(), chance].concat()),
        ] {
            assert_eq!(found(&pdf(dictionary, &data)), 0, "{dictionary}");
        }
    }

    fn page(text: &str, author: &str) -> Vec<u8> {
        let content = format!("BT /F 12 Tf 20 50 Td {text} TJ ET");
        let length = content.len();
        format!(
            "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R\n\
             /Resources << /Font << /F 5 0 R >> >> >>\nendobj\n\
             4 0 obj\n<< /Length {length} >>\nstream\n{content}\nendstream\nendobj\n\
             5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
             6 0 obj\n<< /Author ({author}) >>\nendobj\n\
             trailer\n<< /Size 7 /Root 1 0 R /Info 6 0 R >>\n%%EOF\n"
        )
        .into_bytes()
    }

    #[test]
    fn a_word_only_poppler_reads_is_found_in_a_replaced_pdf() {
        let poppler = Poppler::find();
        if !poppler.is_complete() {
            // Not `println`: that is shown only when the test fails.
            let _ = std::io::Write::write_all(
                &mut std::io::stderr(),
                b"NOT CHECKED: words that only Poppler reads, since pdftotext or pdfinfo is not installed\n",
            );
            return;
        }
        let kerned = page("[(Sec) 20 (ret Co) -15 (urse)]", "A");
        let escaped = page("[(One)]", r"Secret\040C\157urse");
        let clean = page("[(Two)]", "A");
        for pdf in [&kerned, &escaped, &clean] {
            assert_eq!(found(pdf), 0, "the bytes alone must not show the word");
        }
        let folder = std::env::temp_dir().join(format!("difftych-history-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        git(&folder, &["init", "--quiet"]);
        for (text, info) in [(&kerned, &escaped), (&clean, &clean)] {
            std::fs::write(folder.join("text.pdf"), text).unwrap();
            std::fs::write(folder.join("info.pdf"), info).unwrap();
            git(&folder, &["add", "."]);
            git(&folder, &["commit", "--quiet", "-m", "test: a"]);
        }
        let words = parse(LIST).unwrap();
        let place = folder.join(".git").display().to_string();
        let cleared = Cleared::read(&folder.join("cleared"), "test");
        let mut contents = Contents { words: &words, poppler, cleared, seen: HashSet::new() };
        let mut look = || {
            let mut hits = search_history(&mut contents, None, &place, "--all").unwrap();
            hits.sort();
            (hits, std::mem::take(&mut contents.seen).len())
        };
        let (hits, searched) = look();
        // What was clean is not searched again; what was not must be found again.
        let (again, rest) = look();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!((again, searched, rest), (hits.clone(), 3, 2));
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert!(hits[0].starts_with("info.pdf in the history (") && hits[0].contains("(pdfinfo)"));
        assert!(hits[1].starts_with("text.pdf in the history (") && hits[1].contains("(pdftotext)"));
    }
}
