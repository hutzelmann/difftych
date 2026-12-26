//! Looks for private words in all files, their earlier versions and their names, in commits with
//! author and committer, and in the names of branches and tags. The words stand only in
//! openspec/local.md, which git ignores.

use std::io::Write;
use std::process::{Command, Stdio};

use regex::bytes::Regex;

use crate::poppler::{Poppler, Text};
use crate::{files, pdf, report};

const LIST: &str = "openspec/local.md";
const HEADING: &str = "## Private words";
/// Below it stands the one `Name <address>` that may be author and committer.
const AUTHOR: &str = "## Public author";

pub fn run() -> Result<(), String> {
    let Ok(list) = std::fs::read_to_string(LIST) else {
        println!("private words: not checked, there is no {LIST} (see CONTRIBUTING.md)");
        return Ok(());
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
    let mut poppler = Poppler::find();
    if !poppler.is_complete() {
        println!(
            "private words: text of PDFs read in part only, pdftotext and pdfinfo (Poppler) are missing"
        );
    }
    let mut violations = search_files(&words, &mut poppler)?;
    violations.extend(search_history(&words, author, ".git", &poppler)?);
    violations.extend(search_refs(&words, author)?);
    violations.sort();
    violations.dedup();
    report("Private words found", &violations)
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

/// The private words: a word or phrase, or a pattern between slashes.
fn parse(list: &str) -> Result<Vec<Regex>, String> {
    let words: Vec<Regex> = items(list, HEADING).map(pattern).collect::<Result<_, _>>()?;
    if words.is_empty() { Err(format!("no list below {HEADING:?}")) } else { Ok(words) }
}

fn pattern(item: &str) -> Result<Regex, String> {
    let pattern = match item.strip_prefix('/').and_then(|rest| rest.strip_suffix('/')) {
        Some(pattern) if !pattern.is_empty() => format!("(?i){pattern}"),
        // Whole words only; an underscore separates, as in names of files and functions.
        _ => format!(r"(?i)(?:^|[^\p{{L}}\p{{N}}]){}(?:[^\p{{L}}\p{{N}}]|$)", regex::escape(item)),
    };
    Regex::new(&pattern).map_err(|error| error.to_string())
}

fn search_files(words: &[Regex], poppler: &mut Poppler) -> Result<Vec<String>, String> {
    let mut violations = Vec::new();
    for path in files::of_repository()? {
        let name = path.display().to_string();
        let bytes = std::fs::read(&path).map_err(|error| format!("{name}: {error}"))?;
        violations.extend(search(words, &format!("name of {name}"), name.as_bytes()));
        violations.extend(search(words, &name, &bytes));
        violations.extend(search_texts(words, &name, &poppler.read_file(&path, &bytes)));
    }
    Ok(violations)
}

fn search_texts(words: &[Regex], place: &str, texts: &[Text]) -> Vec<String> {
    let found =
        texts.iter().flat_map(|text| search(words, &format!("{place} ({})", text.program), &text.bytes));
    found.collect()
}

/// A commit: its name, author, committer and message, each from a new line.
fn search_commit(words: &[Regex], author: Option<&str>, commit: &[u8]) -> Vec<String> {
    let mut parts = commit.trim_ascii_start().splitn(4, |byte| *byte == b'\n');
    let mut part = || parts.next().unwrap_or_default();
    let name = String::from_utf8_lossy(part());
    let mut violations = search_person(words, author, &format!("author of commit {name}"), part());
    violations.extend(search_person(words, author, &format!("committer of commit {name}"), part()));
    violations.extend(search(words, &format!("message of commit {name}"), part()));
    violations
}

/// `Name <address>`; only the public author as a whole is let through.
fn search_person(words: &[Regex], author: Option<&str>, place: &str, person: &[u8]) -> Vec<String> {
    if author.is_some_and(|author| author.as_bytes() == person) {
        return Vec::new();
    }
    search(words, place, person)
}

/// A branch or tag: its name; of a tag with a message also who made it and the message.
fn search_ref(words: &[Regex], author: Option<&str>, reference: &[u8]) -> Vec<String> {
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

fn search_refs(words: &[Regex], author: Option<&str>) -> Result<Vec<String>, String> {
    let format = "--format=%(refname)%0a%(taggername) %(taggeremail)%0a%(contents)%00";
    let refs = files::output("git", &["for-each-ref", format, "refs/heads", "refs/tags"])?;
    Ok(refs.split(|byte| *byte == 0).flat_map(|one| search_ref(words, author, one)).collect())
}

/// All versions of all files in all branches, and all commits. `folder` is the one of git.
fn search_history(
    words: &[Regex],
    author: Option<&str>,
    folder: &str,
    poppler: &Poppler,
) -> Result<Vec<String>, String> {
    let format = "--format=%h%n%an <%ae>%n%cn <%ce>%n%B%x00";
    let commits = files::output("git", &["--git-dir", folder, "log", "--all", format])?;
    let mut violations: Vec<String> =
        commits.split(|byte| *byte == 0).flat_map(|commit| search_commit(words, author, commit)).collect();
    let objects = files::output("git", &["--git-dir", folder, "rev-list", "--objects", "--all"])?;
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
        let (kind, bytes) =
            object(&mut to, &mut from, id).map_err(|error| format!("git cat-file {id}: {error}"))?;
        if kind == "blob" {
            let place = format!("{path} in the history ({})", &id[..id.len().min(10)]);
            violations.extend(search(words, &format!("name of {place}"), path.as_bytes()));
            violations.extend(search(words, &place, &bytes));
            violations.extend(search_texts(words, &place, &poppler.read_bytes(&bytes)?));
        }
    }
    drop(to);
    reader.wait().map_err(|error| format!("git cat-file: {error}"))?;
    Ok(violations)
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
fn search(words: &[Regex], place: &str, bytes: &[u8]) -> Vec<String> {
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
fn search_wide(words: &[Regex], place: &str, bytes: &[u8]) -> Vec<String> {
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

fn search_plain(words: &[Regex], place: &str, bytes: &[u8]) -> Vec<String> {
    let found = words.iter().filter_map(|word| word.find(bytes));
    let line = |at: usize| bytes[..at].iter().filter(|byte| **byte == b'\n').count() + 1;
    found
        .map(|hit| {
            format!("{place}:{}: {:?}", line(hit.start()), String::from_utf8_lossy(hit.as_bytes()).trim())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{parse, public_author, search, search_commit, search_history, search_ref};
    use crate::poppler::Poppler;
    use std::io::Write;
    use std::path::Path;
    use std::process::Command;

    const LIST: &str = "# Local\n- not this\n\n## Private words\n\n- Secret Course\n- /Z\\d{4}-\\d+/\n\n## More\n- nor this\n";

    fn found(bytes: &[u8]) -> usize {
        search(&parse(LIST).unwrap(), "file", bytes).len()
    }

    #[test]
    fn only_the_list_below_the_heading_counts() {
        assert_eq!(parse(LIST).unwrap().len(), 2);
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

    /// Runs git in a folder, free of the settings of the user and of a hook that runs the tests.
    fn git(folder: &Path, arguments: &[&str]) {
        let mut command = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        command.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_SYSTEM", "/dev/null");
        command.args(["-c", "user.name=A", "-c", "user.email=a@example.org"]);
        let output = command.current_dir(folder).args(arguments).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }

    #[test]
    fn a_word_only_poppler_reads_is_found_in_a_replaced_pdf() {
        let mut poppler = Poppler::find();
        if !poppler.is_complete() {
            println!("not tested, pdftotext and pdfinfo (Poppler) are missing");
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
        let mut hits = search_history(&words, None, &place, &poppler).unwrap();
        hits.sort();
        // What was read as a file is not read again.
        poppler.read_file(&folder.join("text.pdf"), &kerned);
        let rest = search_history(&words, None, &place, &poppler).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert!(hits[0].starts_with("info.pdf in the history (") && hits[0].contains("(pdfinfo)"));
        assert!(hits[1].starts_with("text.pdf in the history (") && hits[1].contains("(pdftotext)"));
        assert_eq!(rest, hits[..1]);
    }
}
