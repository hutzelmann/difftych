//! Fonts, tables and code from others that lie inside the crates, under licences of their own.

use std::path::{Path, PathBuf};

use regex::Regex;

pub struct Embedded {
    pub title: &'static str,
    /// Crate that brings the licence text.
    pub holder: &'static str,
    /// Its file with the text.
    pub text: &'static str,
    pub licence: &'static str,
    /// Crates that hold the data.
    pub inside: &'static str,
    pub origin: &'static str,
    /// Crate and start of the path of the embedded files.
    files: &'static [(&'static str, &'static str)],
}

pub const EMBEDDED: &[Embedded] = &[
    Embedded {
        title: "Foxit fonts of PDFium (FoxitSans, FoxitSerif, FoxitFixed, FoxitSymbol, FoxitDingbats)",
        holder: "hayro-font",
        text: "assets/LICENSE_FOXIT",
        licence: "BSD-3-Clause",
        inside: "hayro-font",
        origin: "Original code copyright 2014 Foxit Software Inc. http://www.foxitsoftware.com",
        files: &[("hayro-font", "assets/Foxit")],
    },
    Embedded {
        title: "Adobe character maps (CMap resources)",
        holder: "hayro-cmap",
        text: "assets/LICENSE.txt",
        licence: "BSD-3-Clause",
        inside: "hayro-cmap",
        origin: "Source: https://github.com/adobe-type-tools/cmap-resources, packed for hayro",
        files: &[("hayro-cmap", "assets/cmaps.brotli")],
    },
    Embedded {
        title: "Adobe Glyph List and ITC Zapf Dingbats Glyph List",
        holder: "read-fonts",
        text: "data/glyphlist.txt",
        licence: "BSD-3-Clause",
        inside: "hayro-font, read-fonts",
        origin: "Source: https://github.com/adobe-type-tools/agl-aglfn",
        files: &[],
    },
    Embedded {
        title: "Colour profiles CGATS001Compat-v2-micro and ProPhoto-v2-micro",
        holder: "hayro-interpret",
        text: "assets/CGATS_LICENSE.txt",
        licence: "CC0-1.0",
        inside: "hayro-interpret, hayro-jpeg2000",
        origin: "Source: https://github.com/saucecontrol/Compact-ICC-Profiles",
        files: &[
            ("hayro-interpret", "assets/CGATS001Compat-v2-micro.icc"),
            ("hayro-jpeg2000", "assets/CGATS001Compat-v2-micro.icc"),
            ("hayro-jpeg2000", "assets/ProPhoto-v2-micro.icc"),
        ],
    },
    Embedded {
        title: "Colour profile LAB",
        holder: "hayro-jpeg2000",
        text: "assets/LICENSE.txt",
        licence: "CC0-1.0",
        inside: "hayro-interpret, hayro-jpeg2000",
        origin: "Made for hayro with Little CMS",
        files: &[("hayro-interpret", "assets/LAB.icc"), ("hayro-jpeg2000", "assets/LAB.icc")],
    },
    Embedded {
        title: "Code ported from pdf.js (colours, encryption)",
        holder: "hayro-syntax",
        text: "LICENSE-APACHE",
        licence: "Apache-2.0",
        inside: "hayro-interpret, hayro-syntax",
        origin: "Source: https://github.com/mozilla/pdf.js, by Mozilla and others; changed for hayro",
        files: &[],
    },
];

/// Files the code of a crate embeds that no entry names, and named ones it no longer embeds.
pub fn unnamed(name: &str, folder: &Path) -> Result<Vec<String>, String> {
    let named: Vec<&str> = EMBEDDED
        .iter()
        .flat_map(|entry| entry.files)
        .filter(|(holder, _)| *holder == name)
        .map(|(_, start)| *start)
        .collect();
    let mut sources = Vec::new();
    code_below(&folder.join("src"), &mut sources)?;
    let mut found = Vec::new();
    for path in sources {
        let code = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        found.extend(embeds(&String::from_utf8_lossy(&code))?);
    }
    Ok(compared(name, &named, &found))
}

fn compared(name: &str, named: &[&str], found: &[String]) -> Vec<String> {
    let new = found.iter().filter(|file| !named.iter().any(|start| file.starts_with(start)));
    let gone = named.iter().filter(|start| !found.iter().any(|file| file.starts_with(**start)));
    let new = new.map(|file| format!("{name} embeds {file}"));
    new.chain(gone.map(|start| format!("{name} no longer embeds {start}"))).collect()
}

/// Paths of embedded files from the folder of the crate. Code that is included has its licence.
fn embeds(code: &str) -> Result<Vec<String>, String> {
    let pattern = Regex::new(r#"include_(?:bytes|str)!\s*\(\s*(?:"(?:\.\./)*([^"]*)"|([^)]*))"#)
        .map_err(|error| error.to_string())?;
    let path = |found: regex::Captures| {
        found.get(1).or(found.get(2)).map(|path| path.as_str().to_owned()).unwrap_or_default()
    };
    Ok(pattern.captures_iter(code).map(path).collect())
}

fn code_below(folder: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
    let message = |error: std::io::Error| format!("{}: {error}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(message)? {
        let path = entry.map_err(message)?.path();
        if path.is_dir() {
            code_below(&path, found)?;
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{compared, embeds};

    #[test]
    fn embedded_files_are_found_in_code() {
        let code = r#"a(include_bytes!("../../assets/a.icc")); include_str!(
            "../assets/b.txt"); include!("tables.rs"); include_bytes!(concat!("x", "y"))"#;
        assert_eq!(embeds(code).unwrap(), ["assets/a.icc", "assets/b.txt", r#"concat!("x", "y""#]);
    }

    #[test]
    fn new_and_gone_files_are_told() {
        let found = ["assets/One.pfb".to_owned(), "assets/Two.pfb".to_owned()];
        assert!(compared("a", &["assets/One", "assets/Two"], &found).is_empty());
        assert_eq!(compared("a", &["assets/One"], &found), ["a embeds assets/Two.pfb"]);
        assert_eq!(compared("a", &["assets/"], &[]), ["a no longer embeds assets/"]);
    }
}
