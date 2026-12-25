//! Writes small PDFs, one object after another, so that a test can change one thing at a time.

/// Objects by number, from 1. The first one is the catalog.
#[derive(Clone, Default)]
pub struct File {
    objects: Vec<Vec<u8>>,
    trailer: String,
}

impl File {
    pub fn add(&mut self, object: impl Into<Vec<u8>>) -> usize {
        self.objects.push(object.into());
        self.objects.len()
    }

    /// A stream with the entries of its dictionary, without its length.
    pub fn stream(&mut self, entries: &str, data: &[u8]) -> usize {
        let mut object = format!("<< {entries} /Length {} >>\nstream\n", data.len()).into_bytes();
        object.extend(data);
        object.extend(b"\nendstream");
        self.add(object)
    }

    /// More entries for the trailer, such as the place of the metadata.
    pub fn trailer(&mut self, entries: &str) {
        self.trailer.push_str(entries);
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut places = Vec::new();
        for (i, object) in self.objects.iter().enumerate() {
            places.push(bytes.len());
            bytes.extend(format!("{} 0 obj\n", i + 1).bytes());
            bytes.extend(object);
            bytes.extend(b"\nendobj\n");
        }
        let (start, count) = (bytes.len(), places.len() + 1);
        bytes.extend(format!("xref\n0 {count}\n0000000000 65535 f \n").bytes());
        places.iter().for_each(|place| bytes.extend(format!("{place:010} 00000 n \n").bytes()));
        let trailer = format!("trailer\n<< /Size {count} /Root 1 0 R {} >>\n", self.trailer);
        bytes.extend(trailer.bytes());
        bytes.extend(format!("startxref\n{start}\n%%EOF\n").bytes());
        bytes
    }
}

pub const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

/// A document of simple pages: for each its content and more entries of its dictionary. Helvetica
/// is F1. The catalog is object 1, the page tree 2, the font 3; then come two objects for each page,
/// its content and the page itself.
pub fn pages(catalog: &str, pages: &[(&str, &str)]) -> File {
    let mut file = File::default();
    file.add(format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"));
    let kids: String = (0..pages.len()).map(|i| format!("{} 0 R ", 5 + 2 * i)).collect();
    file.add(format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()));
    file.add(HELVETICA);
    for (content, entries) in pages {
        let content = file.stream("", content.as_bytes());
        let own = |key: &str, value| if entries.contains(key) { "" } else { value };
        let size = own("/MediaBox", "/MediaBox [0 0 300 200]");
        let fonts = own("/Resources", "/Resources << /Font << /F1 3 0 R >> >>");
        file.add(format!("<< /Type /Page /Parent 2 0 R {size} {fonts} /Contents {content} 0 R {entries} >>"));
    }
    file
}
