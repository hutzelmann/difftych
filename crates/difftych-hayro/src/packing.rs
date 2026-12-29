//! Whether the data of a stream is all there.

use flate2::{Decompress, FlushDecompress, Status};
use hayro_interpret::hayro_syntax::Filter;
use hayro_interpret::hayro_syntax::object::stream::{FilterResult, ImageDecodeParams};
use hayro_interpret::hayro_syntax::object::{Array, Dict, Name, Object, Stream};

use crate::picture::MOST_PIXELS;
use crate::pixels::{entry, whole};

/// From good to bad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum State {
    Whole,
    /// It can be unpacked, but nothing says whether all of it is there.
    Unproven,
    Damaged,
    Lost,
}

impl State {
    pub(crate) fn of(stream: &Stream<'_>) -> Self {
        Self::of_unpacked(stream, unpack(stream).as_ref().map(|unpacked| &*unpacked.data))
    }

    /// For data that [`unpack`] gave already; `None` when that did not work.
    ///
    /// hayro gives what it could unpack of damaged data without a word, so compare the checksum.
    pub(crate) fn of_unpacked(stream: &Stream<'_>, data: Option<&[u8]>) -> Self {
        let filters = stream.filters();
        let flate = filters.first() == Some(&Filter::FlateDecode);
        let other_picture = [Filter::JpxDecode, Filter::Jbig2Decode, Filter::CcittFaxDecode];
        if filters.contains(&Filter::DctDecode) {
            if flate && !fits_its_checksum(&stream.raw_data()) {
                return Self::Damaged;
            }
            return if data.is_some() { Self::Whole } else { Self::Lost };
        }
        // Nothing is known of them here; hayro warns of them when it draws them.
        if filters.iter().any(|filter| other_picture.contains(filter)) {
            return Self::Whole;
        }
        let Some(data) = data else { return Self::Lost };
        let packed = stream.raw_data();
        if filters.is_empty() {
            // Zeros count as space in a content, so what they took the place of is gone unseen.
            let zeros = || data.split(|byte| *byte != 0).any(|run| run.len() >= 8);
            let promised =
                stream.dict().get::<u32>(b"Length").and_then(|length| usize::try_from(length).ok());
            return if promised == Some(packed.len()) && !zeros() { Self::Whole } else { Self::Unproven };
        }
        if !flate {
            return Self::Unproven;
        }
        if packed.is_empty() {
            return Self::Lost;
        }
        // A predictor or a second packing was undone too, but the checksum is that of the data before.
        let parameters = [b"DecodeParms".as_slice(), b"DP"];
        if filters.len() > 1 || parameters.iter().any(|key| stream.dict().contains_key(*key)) {
            return match fits_its_checksum(&packed) {
                true if filters.len() == 1 => Self::Whole,
                // Nothing vouches for the second packing.
                true => Self::Unproven,
                false => Self::Damaged,
            };
        }
        // Some programs count a line end after the data into its length.
        let end = &packed[packed.len().saturating_sub(8)..];
        let sum = adler32(data).to_be_bytes();
        match end.windows(4).any(|window| window == sum) {
            true => Self::Whole,
            false if data.is_empty() => Self::Lost,
            false => Self::Damaged,
        }
    }
}

/// The data without its packing. Images of one bit keep one bit for each pixel. `None` when that does
/// not work, for JPEG 2000, and for a fax image that claims to be larger than any page that is drawn.
pub(crate) fn unpack<'a>(stream: &Stream<'a>) -> Option<FilterResult<'a>> {
    let filters = stream.filters();
    let dict = stream.dict();
    let mut settings = ImageDecodeParams::default();
    if filters.contains(&Filter::JpxDecode) {
        return None;
    } else if filters.contains(&Filter::DctDecode) {
        settings = jpeg_settings(dict);
    } else if filters.contains(&Filter::Jbig2Decode) || filters.contains(&Filter::CcittFaxDecode) {
        let size = [whole(dict, b"Width", b"W")?, whole(dict, b"Height", b"H")?];
        let is_fax = filters.contains(&Filter::CcittFaxDecode);
        if size[0].checked_mul(size[1])? as f32 > MOST_PIXELS || is_fax && columns(dict) != Some(size[0]) {
            return None;
        }
        settings.is_indexed = true;
        settings.height = u32::try_from(size[1]).ok()?;
    }
    stream.decoded_image(&settings).ok()
}

/// How wide a fax image is by the parameters of the last packing.
fn columns(dict: &Dict<'_>) -> Option<usize> {
    let of = |parameters: &Dict<'_>| Some(whole(parameters, b"Columns", b"Columns").unwrap_or(1728));
    match entry(dict, b"DecodeParms", b"DP")? {
        Object::Dict(parameters) => of(&parameters),
        Object::Array(list) => of(&list.iter::<Object<'_>>().last()?.into_dict()?),
        _ => None,
    }
}

/// Unpacks the data once more, piece by piece, to its end and the checksum there.
fn fits_its_checksum(packed: &[u8]) -> bool {
    let mut unpacker = Decompress::new(true);
    let mut room = vec![0; 1 << 16];
    let mut rest = packed;
    loop {
        let (read, written) = (unpacker.total_in(), unpacker.total_out());
        match unpacker.decompress(rest, &mut room, FlushDecompress::None) {
            Ok(Status::StreamEnd) => return true,
            Ok(_) if (unpacker.total_in(), unpacker.total_out()) != (read, written) => {}
            _ => return false,
        }
        let read = usize::try_from(unpacker.total_in() - read).unwrap_or(usize::MAX);
        rest = rest.get(read..).unwrap_or_default();
    }
}

/// What hayro tells its decoder when it draws the JPEG.
fn jpeg_settings(image: &Dict<'_>) -> ImageDecodeParams {
    let number = |keys: [&[u8]; 2]| keys.iter().find_map(|key| image.get::<u32>(*key)).unwrap_or(0);
    // The decoder asks for the number of colours only when it is an unusual one.
    let space = image.get::<Array<'_>>(b"ColorSpace").unwrap_or_default();
    let colours = match space.iter::<Object<'_>>().collect::<Vec<_>>().as_slice() {
        [Object::Name(kind), Object::Array(names), ..] if kind.as_ref() == b"DeviceN" => {
            u8::try_from(names.iter::<Name<'_>>().count()).ok()
        }
        _ => None,
    };
    ImageDecodeParams {
        num_components: colours,
        width: number([b"W", b"Width"]),
        height: number([b"H", b"Height"]),
        ..ImageDecodeParams::default()
    }
}

fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    let (mut a, mut b) = (1, 0);
    // So many steps cannot overflow 32 bits.
    for part in data.chunks(5552) {
        for byte in part {
            a += u32::from(*byte);
            b += a;
        }
        a %= MODULUS;
        b %= MODULUS;
    }
    b << 16 | a
}

#[cfg(test)]
mod tests {
    use super::{adler32, fits_its_checksum};
    use std::io::Write as _;

    #[test]
    fn packed_data_is_whole_up_to_its_checksum() {
        let mut packer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        let data: Vec<u8> = (0..300_000_u32).map(|i| (i.wrapping_mul(i) >> 7) as u8).collect();
        packer.write_all(&data).unwrap();
        let packed = packer.finish().unwrap();
        assert!(fits_its_checksum(&packed));
        assert!(fits_its_checksum(&[packed.as_slice(), b"\r\n"].concat()), "a line end after it");
        for end in [0, 1, 2, packed.len() / 2, packed.len() - 4, packed.len() - 1] {
            assert!(!fits_its_checksum(&packed[..end]), "cut at {end}");
        }
        for place in (0..packed.len()).step_by(packed.len() / 50) {
            let mut damaged = packed.clone();
            damaged[place] ^= 0x10;
            assert!(!fits_its_checksum(&damaged), "changed at {place}");
        }
    }

    #[test]
    fn checksums_are_those_of_zlib() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(adler32(&[255; 100_000]), 0x149a_302c);
    }
}
