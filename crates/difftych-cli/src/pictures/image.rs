//! Pixels on their way to a file.

use std::path::Path;

use difftych_model::Picture;

use crate::Format;

/// What lies around a page that is smaller than its partner, and between the two sides. Neither
/// white paper nor any of the levels on it.
const AROUND: u8 = 228;
/// More the WebP format cannot hold.
const LONGEST_WEBP: usize = 16_383;

/// Red, green, blue, row by row from the top.
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// Whether the picture of one side can be drawn at all, whatever the format.
pub fn can_be_drawn([width, height]: [f32; 2]) -> Result<(), String> {
    if difftych_hayro::can_be_drawn([width, height]) {
        return Ok(());
    }
    Err(format!(
        "{width:.0} x {height:.0} pixels are too many for a picture, which ends at {} million pixels \
         and {} each way; take a lower --dpi",
        difftych_hayro::MOST_PIXELS / 1e6,
        difftych_hayro::LONGEST_SIDE
    ))
}

/// Whether a file of this format can hold so many pixels.
pub fn fits([width, height]: [usize; 2], format: Format) -> Result<(), String> {
    if format == Format::Png || width.max(height) <= LONGEST_WEBP {
        return Ok(());
    }
    Err(format!(
        "{width} x {height} pixels are too many for WebP, which ends at {LONGEST_WEBP} each way; \
         take a lower --dpi or --format png"
    ))
}

impl From<Picture> for Image {
    fn from(picture: Picture) -> Self {
        Self { width: picture.width as usize, height: picture.height as usize, pixels: picture.pixels }
    }
}

impl Image {
    /// Puts images beside each other, each at the top of a place of `size`, with a gap between
    /// them. A missing one leaves its place empty.
    pub fn row(images: &[Option<&Self>], size: [usize; 2], gap: usize) -> Self {
        let [place, height] = size;
        let width = images.len() * place + images.len().saturating_sub(1) * gap;
        let mut pixels = vec![AROUND; width * height * 3];
        for (i, image) in images.iter().enumerate() {
            let Some(image) = image else { continue };
            let left = i * (place + gap) * 3;
            let rows = image.pixels.chunks_exact(image.width * 3);
            for (to, from) in pixels.chunks_exact_mut(width * 3).zip(rows) {
                to[left..left + from.len()].copy_from_slice(from);
            }
        }
        Self { width, height, pixels }
    }

    /// Writes the file. The same pixels give the same bytes.
    pub fn save(&self, path: &Path, format: Format) -> Result<(), String> {
        let bytes = match format {
            Format::Webp => self.webp(),
            Format::Png => self.png(),
        };
        bytes
            .and_then(|bytes| std::fs::write(path, bytes).map_err(|error| error.to_string()))
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    fn webp(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        image_webp::WebPEncoder::new(&mut bytes)
            .encode(&self.pixels, self.width as u32, self.height as u32, image_webp::ColorType::Rgb8)
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    }

    fn png(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
        writer.write_image_data(&self.pixels).map_err(|error| error.to_string())?;
        writer.finish().map_err(|error| error.to_string())?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::{AROUND, Image};

    #[test]
    fn a_smaller_page_stands_at_the_top_left_of_its_place() {
        let one = Image { width: 1, height: 1, pixels: vec![1, 2, 3] };
        let both = Image::row(&[None, Some(&one)], [2, 2], 1);
        assert_eq!((both.width, both.height), (5, 2));
        let mut expected = vec![AROUND; 30];
        expected[9..12].copy_from_slice(&[1, 2, 3]);
        assert_eq!(both.pixels, expected);
    }
}
