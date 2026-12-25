//! Whether the data of a stream is all there.

use hayro_interpret::hayro_syntax::Filter;
use hayro_interpret::hayro_syntax::object::Stream;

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
        Self::of_unpacked(stream, stream.decoded_data().ok().as_deref())
    }

    /// For data that is unpacked already; `None` when that did not work.
    ///
    /// hayro gives what it could unpack of damaged data without a word, so compare the checksum.
    pub(crate) fn of_unpacked(stream: &Stream<'_>, data: Option<&[u8]>) -> Self {
        let filters = stream.filters();
        let plain =
            filters.as_slice() == [Filter::FlateDecode] && !stream.dict().contains_key(b"DecodeParms");
        // Unpacking pictures only to see whether it works would take long, and hayro warns of them.
        let picture = [Filter::DctDecode, Filter::JpxDecode, Filter::Jbig2Decode, Filter::CcittFaxDecode];
        if filters.iter().any(|filter| picture.contains(filter)) {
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
        if !plain {
            return Self::Unproven;
        }
        if packed.is_empty() {
            return Self::Lost;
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
    use super::adler32;

    #[test]
    fn checksums_are_those_of_zlib() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(adler32(&[255; 100_000]), 0x149a_302c);
    }
}
