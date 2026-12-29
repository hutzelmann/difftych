//! What an image shows, however it is stored: grey values as RGB, one bit or eight for each pixel, a
//! palette, and another compression all make the same pixels.

use std::borrow::Cow;

use difftych_model::{Digest, Hasher};
use hayro_interpret::hayro_syntax::object::stream::{FilterResult, ImageColorSpace};
use hayro_interpret::hayro_syntax::object::{Dict, Object, Stream};

use crate::profile;

/// What a digest starts with, a number for each kind. Other digests of images start with other ones.
const RASTER: u64 = 101;
const STENCIL: u64 = 102;

/// Undoes the packing of a stream.
pub(crate) type Unpack<'u, 'a> = &'u mut dyn FnMut(&Stream<'a>) -> Option<FilterResult<'a>>;

/// Of the pixels as a screen shows them, 8 bits for each part of a colour. `None` for an image in
/// colours that need a profile, with a damaged or missing part, or with a mask of a rare kind.
pub(crate) fn digest<'a>(image: &Stream<'a>, unpack: Unpack<'_, 'a>) -> Option<Digest> {
    let dict = image.dict();
    let mut hasher = Hasher::default();
    if is_stencil(dict) {
        hasher.word(STENCIL);
        Plane::new(image, Space::Grey, unpack)?.add_to(&mut hasher, true);
        return Some(hasher.finish());
    }
    let space = Space::of(entry(dict, b"ColorSpace", b"CS")?)?;
    // All that can be known without the pixels comes first, since unpacking takes time.
    let mask = Mask::of(dict)?;
    let plane = Plane::new(image, space, unpack)?;
    hasher.word(RASTER);
    plane.add_to(&mut hasher, false);
    match mask {
        Mask::None => {}
        Mask::Soft(mask) => Plane::new(&mask, Space::Grey, unpack)?.add_opacity(&mut hasher, false),
        Mask::Cut(mask) => Plane::new(&mask, Space::Grey, unpack)?.add_opacity(&mut hasher, true),
        Mask::Colours(ranges) => plane.without(&ranges)?.add_opacity(&mut hasher, false),
    }
    Some(hasher.finish())
}

/// An entry by its long or its short name.
pub(crate) fn entry<'a>(dict: &Dict<'a>, long: &[u8], short: &[u8]) -> Option<Object<'a>> {
    dict.get::<Object<'_>>(long).or_else(|| dict.get::<Object<'_>>(short))
}

pub(crate) fn whole(dict: &Dict<'_>, long: &[u8], short: &[u8]) -> Option<usize> {
    let number = dict.get::<u32>(long).or_else(|| dict.get::<u32>(short))?;
    usize::try_from(number).ok()
}

fn is_true(dict: &Dict<'_>, long: &[u8], short: &[u8]) -> bool {
    dict.get::<bool>(long).or_else(|| dict.get::<bool>(short)).unwrap_or(false)
}

fn is_stencil(dict: &Dict<'_>) -> bool {
    is_true(dict, b"ImageMask", b"IM")
}

/// Whether a colour space is described by a profile for sRGB. That is what a screen assumes for
/// colours without a profile.
pub(crate) fn is_srgb(space: &Object<'_>) -> bool {
    let Object::Array(parts) = space else { return false };
    let mut parts = parts.iter::<Object<'_>>();
    let is_profile = matches!(parts.next(), Some(Object::Name(name)) if name.as_ref() == b"ICCBased");
    let Some(Object::Stream(stream)) = parts.next().filter(|_| is_profile) else { return false };
    let Ok(data) = stream.decoded_data() else { return false };
    stream.dict().get::<i32>(b"N") == Some(3) && profile::is_srgb(&data)
}

enum Space {
    Grey,
    Rgb,
    Palette(Vec<[u8; 3]>),
}

impl Space {
    fn of(space: Object<'_>) -> Option<Self> {
        match &space {
            Object::Name(name) => match name.as_ref() {
                b"DeviceGray" | b"G" => Some(Self::Grey),
                b"DeviceRGB" | b"RGB" => Some(Self::Rgb),
                _ => None,
            },
            Object::Array(parts) => {
                let parts: Vec<Object<'_>> = parts.iter().collect();
                match parts.as_slice() {
                    [Object::Name(kind), base, last, colours]
                        if [b"Indexed".as_slice(), b"I"].contains(&kind.as_ref()) =>
                    {
                        Self::palette(base.clone(), last, colours)
                    }
                    [one] => Self::of(one.clone()),
                    _ => is_srgb(&space).then_some(Self::Rgb),
                }
            }
            _ => None,
        }
    }

    fn palette(base: Object<'_>, last: &Object<'_>, colours: &Object<'_>) -> Option<Self> {
        let Object::Number(last) = last else { return None };
        let count = usize::try_from(last.as_i64()).ok()?.min(255) + 1;
        let data = match colours {
            Object::String(data) => Cow::Borrowed(data.as_ref()),
            Object::Stream(data) => data.decoded_data().ok()?,
            _ => return None,
        };
        let colours: Vec<[u8; 3]> = match Self::of(base)? {
            Self::Grey => data.iter().map(|grey| [*grey; 3]).take(count).collect(),
            Self::Rgb => data.as_chunks().0.iter().copied().take(count).collect(),
            Self::Palette(_) => return None,
        };
        (colours.len() == count).then_some(Self::Palette(colours))
    }

    fn parts(&self) -> usize {
        if matches!(self, Self::Rgb) { 3 } else { 1 }
    }
}

enum Mask<'a> {
    None,
    /// How opaque each place is.
    Soft(Stream<'a>),
    /// A stencil that names the places left out.
    Cut(Stream<'a>),
    /// Colours left out, from and to for each part.
    Colours(Vec<u16>),
}

impl<'a> Mask<'a> {
    /// `None` for a mask that is not understood here.
    fn of(dict: &Dict<'a>) -> Option<Self> {
        if whole(dict, b"SMaskInData", b"SMaskInData").is_some_and(|kind| kind != 0) {
            return None;
        }
        match dict.get::<Object<'_>>(b"SMask") {
            Some(Object::Stream(mask)) => {
                let plain = !is_stencil(mask.dict()) && !mask.dict().contains_key(b"Matte");
                return plain.then_some(Self::Soft(mask));
            }
            // "None" stands for no mask.
            Some(Object::Name(_) | Object::Null(_)) | None => {}
            Some(_) => return None,
        }
        match dict.get::<Object<'_>>(b"Mask") {
            Some(Object::Stream(mask)) => is_stencil(mask.dict()).then_some(Self::Cut(mask)),
            Some(Object::Array(ranges)) => Some(Self::Colours(ranges.iter().collect())),
            Some(Object::Null(_)) | None => Some(Self::None),
            Some(_) => None,
        }
    }
}

/// Unpacked samples and what they stand for.
struct Plane<'a> {
    data: Cow<'a, [u8]>,
    size: [usize; 2],
    /// For each sample.
    bits: usize,
    space: Space,
    /// The values that the least and the greatest sample stand for, for each part of a colour.
    range: Vec<(f32, f32)>,
    is_smoothed: bool,
}

impl<'a> Plane<'a> {
    fn new(image: &Stream<'a>, space: Space, unpack: Unpack<'_, 'a>) -> Option<Self> {
        let dict = image.dict();
        let mut size = [whole(dict, b"Width", b"W")?, whole(dict, b"Height", b"H")?];
        let given = whole(dict, b"BitsPerComponent", b"BPC");
        let mut bits = given.or_else(|| is_stencil(dict).then_some(1));
        let unpacked = unpack(image)?;
        if let Some(own) = unpacked.image_data {
            let parts = match own.color_space? {
                ImageColorSpace::Gray => 1,
                ImageColorSpace::Rgb => 3,
                _ => return None,
            };
            if parts != space.parts() {
                return None;
            }
            size = [usize::try_from(own.width).ok()?, usize::try_from(own.height).ok()?];
            bits = Some(own.bits_per_component.into());
        }
        let bits = bits.filter(|bits| [1, 2, 4, 8, 16].contains(bits))?;
        let usual = if let Space::Palette(_) = space { ((1 << bits) - 1) as f32 } else { 1.0 };
        let range = match entry(dict, b"Decode", b"D") {
            Some(Object::Array(range)) => range.iter().collect(),
            _ => vec![(0.0, usual); space.parts()],
        };
        let is_smoothed = is_true(dict, b"Interpolate", b"I");
        let mut plane = Self { data: unpacked.data, size, bits, space, range, is_smoothed };
        let length = plane.row_bytes()?.checked_mul(size[1])?;
        // What comes after the last pixel does not show; too few pixels are a kind of damage.
        if length == 0 || plane.data.len() < length || plane.range.len() != plane.space.parts() {
            return None;
        }
        if let Cow::Owned(data) = &mut plane.data {
            data.truncate(length);
        }
        Some(plane)
    }

    fn row_bytes(&self) -> Option<usize> {
        Some(self.size[0].checked_mul(self.space.parts() * self.bits)?.div_ceil(8))
    }

    fn rows(&self) -> impl Iterator<Item = &[u8]> {
        // The size was checked when the plane was made.
        self.data.chunks_exact(self.row_bytes().unwrap_or(1)).take(self.size[1])
    }

    /// The samples of a row as they are stored.
    fn samples<'r>(&self, row: &'r [u8]) -> impl Iterator<Item = u16> + use<'r, 'a> {
        let bits = self.bits;
        let count = self.size[0] * self.space.parts();
        (0..count).map(move |i| match bits {
            16 => u16::from_be_bytes([row[2 * i], row[2 * i + 1]]),
            8 => row[i].into(),
            _ => {
                let at = i * bits;
                (row[at / 8] >> (8 - bits - at % 8) & ((1 << bits) - 1)).into()
            }
        })
    }

    /// What a sample stands for: a brightness, or a place in the palette.
    fn meaning(&self, part: usize, sample: u16) -> u8 {
        let (from, to) = self.range[part];
        let most = f32::from(u16::MAX >> (16 - self.bits));
        let value = from + f32::from(sample) * (to - from) / most;
        let steps = if let Space::Palette(_) = self.space { 1.0 } else { 255.0 };
        (value * steps + 0.5) as u8
    }

    /// Each row in 8 bits, with the parts of a colour side by side.
    fn colours(&self) -> impl Iterator<Item = Cow<'_, [u8]>> {
        let parts = self.space.parts();
        let is_plain = self.bits == 8
            && !matches!(self.space, Space::Palette(_))
            && self.range.iter().all(|range| *range == (0.0, 1.0));
        // Each sample of 16 bits is worked out by itself.
        let listed = if self.bits == 16 || is_plain { 0 } else { 1 << self.bits };
        let meanings: Vec<Vec<u8>> =
            (0..parts).map(|part| (0..listed).map(|sample| self.meaning(part, sample)).collect()).collect();
        self.rows().map(move |row| {
            if is_plain {
                return Cow::Borrowed(row);
            }
            let values = self.samples(row).enumerate().map(|(i, sample)| {
                let known = meanings[i % parts].get(usize::from(sample)).copied();
                known.unwrap_or_else(|| self.meaning(i % parts, sample))
            });
            match &self.space {
                Space::Palette(colours) => values
                    .flat_map(|place| colours.get(usize::from(place)).or(colours.last()).copied())
                    .flatten()
                    .collect(),
                _ => values.collect(),
            }
        })
    }

    /// Colours that are all grey count as grey values.
    fn add_to(&self, hasher: &mut Hasher, is_turned: bool) {
        self.size.iter().for_each(|side| hasher.word(*side as u64));
        hasher.word(self.is_smoothed.into());
        let has_parts = !matches!(self.space, Space::Grey);
        let is_grey = |row: Cow<'_, [u8]>| row.as_chunks::<3>().0.iter().all(|[r, g, b]| r == g && g == b);
        let has_colour = has_parts && !self.colours().all(is_grey);
        hasher.word(has_colour.into());
        for mut row in self.colours() {
            if has_parts && !has_colour {
                row = row.iter().step_by(3).copied().collect();
            }
            if is_turned {
                row.to_mut().iter_mut().for_each(|value| *value = 255 - *value);
            }
            hasher.bytes(&row);
        }
    }

    /// The same for a mask. One that hides nothing is as good as none.
    fn add_opacity(&self, hasher: &mut Hasher, is_turned: bool) {
        let opaque = if is_turned { 0 } else { 255 };
        if !self.colours().all(|row| row.iter().all(|value| *value == opaque)) {
            self.add_to(hasher, is_turned);
        }
    }

    /// The mask that hides the pixels whose samples all lie in their ranges.
    fn without(&self, ranges: &[u16]) -> Option<Plane<'static>> {
        let parts = self.space.parts();
        let (ranges, []) = ranges.as_chunks::<2>() else { return None };
        if ranges.len() != parts {
            return None;
        }
        let mut data = Vec::with_capacity(self.size[0] * self.size[1]);
        for row in self.rows() {
            let samples: Vec<u16> = self.samples(row).collect();
            let is_hidden = |pixel: &[u16]| {
                pixel.iter().zip(ranges).all(|(sample, [from, to])| (from..=to).contains(&sample))
            };
            data.extend(samples.chunks_exact(parts).map(|pixel| if is_hidden(pixel) { 0 } else { 255 }));
        }
        Some(Plane {
            data: Cow::Owned(data),
            size: self.size,
            bits: 8,
            space: Space::Grey,
            range: vec![(0.0, 1.0)],
            is_smoothed: self.is_smoothed,
        })
    }
}
