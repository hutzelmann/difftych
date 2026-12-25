//! Reads PDF pages into the page model. The only crate that knows hayro.
//!
//! No type of hayro may appear in a public signature here (`cargo xtask imports`).

use hayro_syntax::Pdf;

/// A PDF that could not be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable(pub String);

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "not a readable PDF: {}", self.0)
    }
}

impl std::error::Error for Unreadable {}

/// Number of pages of the PDF in `bytes`.
pub fn page_count(bytes: Vec<u8>) -> Result<usize, Unreadable> {
    let pdf = Pdf::new(bytes).map_err(|error| Unreadable(format!("{error:?}")))?;
    Ok(pdf.pages().len())
}

#[cfg(test)]
mod tests {
    use super::page_count;

    #[test]
    fn counts_the_pages_of_a_pdf_from_latex() {
        let pdf = include_bytes!("../../../tests/cases/M19/before.pdf");
        assert_eq!(page_count(pdf.to_vec()), Ok(2));
    }

    #[test]
    fn refuses_what_is_no_pdf() {
        assert!(page_count(b"plain text".to_vec()).is_err());
    }
}
