//! Fingerprints that are the same on every run and every machine.

/// Stands for some content. Equal digests mean equal content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest(pub u128);

/// Makes a [`Digest`]. Two lanes of 64 bits, a multiplication and a shift for each word. It keeps
/// apart what differs by chance; it is no protection against files made to collide.
#[derive(Debug, Clone)]
pub struct Hasher(u64, u64);

impl Default for Hasher {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325, 0x9e37_79b9_7f4a_7c15)
    }
}

impl Hasher {
    pub fn word(&mut self, value: u64) {
        self.0 = (self.0 ^ value).wrapping_mul(0xff51_afd7_ed55_8ccd);
        self.0 ^= self.0 >> 32;
        self.1 = (self.1.rotate_left(29) ^ value).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        self.1 ^= self.1 >> 29;
    }

    /// Bytes with their number, so that "ab", "c" differs from "a", "bc".
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.word(bytes.len() as u64);
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.word(u64::from_le_bytes(*word));
        }
        if !rest.is_empty() {
            let mut last = [0; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.word(u64::from_le_bytes(last));
        }
    }

    /// A number as it is, except that 0 and -0 are the same.
    pub fn number(&mut self, value: f64) {
        self.word((value + 0.0).to_bits());
    }

    pub fn digest(&mut self, digest: Digest) {
        self.word((digest.0 >> 64) as u64);
        self.word(digest.0 as u64);
    }

    pub fn finish(mut self) -> Digest {
        // Two more rounds carry the last word into all bits.
        self.word(0x5bd1_e995);
        self.word(self.0 ^ self.1.rotate_left(17));
        Digest(u128::from(self.0) << 64 | u128::from(self.1))
    }
}

#[cfg(test)]
mod tests {
    use super::{Digest, Hasher};
    use std::collections::HashSet;

    fn of(parts: &[&[u8]]) -> Digest {
        let mut hasher = Hasher::default();
        parts.iter().for_each(|part| hasher.bytes(part));
        hasher.finish()
    }

    #[test]
    fn stays_the_same_between_versions_and_machines() {
        assert_eq!(of(&[b"difftych"]).0, 0xf02a3a30efd14e20f84709862d87b067);
    }

    #[test]
    fn one_bit_or_another_split_gives_another_digest() {
        let mut seen = HashSet::new();
        let data = [0u8; 33];
        seen.insert(of(&[&data]));
        for bit in 0..data.len() * 8 {
            let mut other = data;
            other[bit / 8] ^= 1 << (bit % 8);
            assert!(seen.insert(of(&[&other])), "bit {bit}");
        }
        assert!(seen.insert(of(&[&data[..32]])));
        assert_ne!(of(&[b"ab", b"c"]), of(&[b"a", b"bc"]));
    }

    #[test]
    fn zero_has_no_sign() {
        let of = |value| {
            let mut hasher = Hasher::default();
            hasher.number(value);
            hasher.finish()
        };
        assert_eq!(of(0.0), of(-0.0));
        assert_ne!(of(1.0), of(-1.0));
    }
}
