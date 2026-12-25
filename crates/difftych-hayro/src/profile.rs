//! Whether a colour profile says no more than what is assumed without one: sRGB.

/// Where the list of the parts of a profile starts, and the length of one entry.
const PARTS: usize = 128;
const ENTRY: usize = 12;
/// Red, green and blue of sRGB, as profiles give them.
const PRIMARIES: [(&[u8; 4], [f64; 3]); 3] = [
    (b"rXYZ", [0.4361, 0.2225, 0.0139]),
    (b"gXYZ", [0.3851, 0.7169, 0.0971]),
    (b"bXYZ", [0.1431, 0.0606, 0.7141]),
];
const CURVES: [&[u8; 4]; 3] = [b"rTRC", b"gTRC", b"bTRC"];
/// How bright half of the greatest value is.
const HALF: f64 = 0.2140;
/// Profiles round these numbers in their own ways; nobody sees it.
const NEAR: f64 = 0.002;

pub(crate) fn is_srgb(profile: &[u8]) -> bool {
    let same_primaries = PRIMARIES.iter().all(|(name, wanted)| {
        part(profile, name).is_some_and(|part| {
            wanted.iter().enumerate().all(|(i, wanted)| {
                fixed(part, 8 + 4 * i).is_some_and(|number| (number - wanted).abs() <= NEAR)
            })
        })
    });
    same_primaries
        && CURVES.iter().all(|name| {
            part(profile, name).and_then(half).is_some_and(|bright| (bright - HALF).abs() <= NEAR)
        })
}

fn part<'a>(profile: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let count = whole(profile, PARTS)?;
    let entries = profile.get(PARTS + 4..)?.chunks_exact(ENTRY).take(count);
    let entry = entries.into_iter().find(|entry| entry.starts_with(name))?;
    profile.get(whole(entry, 4)?..)
}

/// How bright a curve makes half of the greatest value.
fn half(curve: &[u8]) -> Option<f64> {
    match curve.get(..4)? {
        b"para" => {
            // The two forms with a straight start, as in the definition of sRGB.
            let more = match curve.get(8..10)? {
                [0, 3] => 0.0,
                [0, 4] => fixed(curve, 32)?,
                _ => return None,
            };
            let [power, slope, shift] = [fixed(curve, 12)?, fixed(curve, 16)?, fixed(curve, 20)?];
            Some((slope * 0.5 + shift).powf(power) + more)
        }
        b"curv" => {
            let count = whole(curve, 8)?;
            let at = |i: usize| {
                let bytes = curve.get(12 + 2 * i..14 + 2 * i)?;
                Some(f64::from(u16::from_be_bytes(bytes.try_into().ok()?)) / 65535.0)
            };
            let middle = count.checked_sub(1).filter(|last| *last > 1)?;
            Some(f64::midpoint(at(middle / 2)?, at(middle.div_ceil(2))?))
        }
        _ => None,
    }
}

fn whole(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at.checked_add(4)?)?.try_into().ok()?;
    usize::try_from(u32::from_be_bytes(bytes)).ok()
}

fn fixed(data: &[u8], at: usize) -> Option<f64> {
    let bytes = data.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(f64::from(i32::from_be_bytes(bytes)) / 65536.0)
}

#[cfg(test)]
mod tests {
    use super::{CURVES, PRIMARIES, is_srgb};

    /// A profile with these primaries and a curve with a straight start and this power.
    fn profile(factor: f64, power: f64) -> Vec<u8> {
        let number = |value: f64| ((value * 65536.0).round() as i32).to_be_bytes();
        let mut parts: Vec<(&[u8; 4], Vec<u8>)> = Vec::new();
        for (name, xyz) in PRIMARIES {
            let mut data = b"XYZ \0\0\0\0".to_vec();
            xyz.iter().for_each(|value| data.extend(number(value * factor)));
            parts.push((name, data));
        }
        for name in CURVES {
            let mut data = b"para\0\0\0\0\0\x03\0\0".to_vec();
            [power, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045]
                .iter()
                .for_each(|value| data.extend(number(*value)));
            parts.push((name, data));
        }
        let mut found = vec![0; 128];
        found.extend((parts.len() as u32).to_be_bytes());
        let mut at = 132 + 12 * parts.len();
        for (name, data) in &parts {
            found.extend(*name);
            found.extend((at as u32).to_be_bytes());
            found.extend((data.len() as u32).to_be_bytes());
            at += data.len();
        }
        parts.iter().for_each(|(_, data)| found.extend(data));
        found
    }

    #[test]
    fn the_numbers_tell_not_the_name() {
        let srgb = profile(1.0, 2.4);
        assert!(is_srgb(&srgb));
        assert!(!is_srgb(&profile(1.1, 2.4)), "other primaries");
        assert!(!is_srgb(&profile(1.0, 1.8)), "another curve");
        assert!((0..srgb.len() - 8).all(|end| !is_srgb(&srgb[..end])), "cut off");
    }
}
