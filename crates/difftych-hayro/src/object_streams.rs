//! Whether the packed objects of a file and the packed lists of its objects are whole. hayro takes
//! what it finds in damaged ones and leaves out the rest without a word.

use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::{Dict, Object, Stream};

use crate::packing::State;
use crate::tree;

pub(crate) fn are_whole(pdf: &Pdf) -> bool {
    pdf.objects().into_iter().all(|object| match object {
        Object::Stream(stream) if holds_objects(stream.dict()) => is_whole(&stream),
        Object::Stream(stream) if is_of_type(stream.dict(), b"XRef") => State::of(&stream) <= State::Unproven,
        _ => true,
    })
}

fn is_of_type(dict: &Dict<'_>, kind: &[u8]) -> bool {
    tree::name(dict, b"Type").is_some_and(|name| name == kind)
}

/// Its entries tell too, since its type may be what is damaged.
fn holds_objects(dict: &Dict<'_>) -> bool {
    is_of_type(dict, b"ObjStm") || dict.contains_key(b"N") && dict.contains_key(b"First")
}

fn is_whole(stream: &Stream<'_>) -> bool {
    let data = stream.decoded_data().ok();
    if State::of_unpacked(stream, data.as_deref()) > State::Unproven {
        return false;
    }
    let number = |key: &[u8]| stream.dict().get::<u32>(key).and_then(|number| usize::try_from(number).ok());
    let (Some(count), Some(first)) = (number(b"N"), number(b"First")) else { return false };
    // One that seems to hold itself has a wrong number, and hides the object that has it by right.
    let own = stream.obj_id().obj_number;
    let held = data.and_then(|data| numbers_of_objects(&data, count, first));
    held.is_some_and(|held| !held.contains(&own))
}

/// The data starts with the number and the place of each object, and the first object comes right
/// after them. `None` when this does not fit.
fn numbers_of_objects(data: &[u8], count: usize, first: usize) -> Option<Vec<u32>> {
    let (list, objects) = data.split_at_checked(first)?;
    let is_digit = |byte: Option<&u8>| byte.is_some_and(u8::is_ascii_digit);
    if is_digit(list.last()) && is_digit(objects.first()) {
        return None;
    }
    let is_space = |byte: &u8| byte.is_ascii_whitespace() || *byte == 0;
    let words = list.split(is_space).filter(|word| !word.is_empty());
    let numbers = words.map(|word| std::str::from_utf8(word).ok()?.parse().ok());
    let numbers = numbers.collect::<Option<Vec<u32>>>()?;
    (numbers.len() == count.checked_mul(2)?).then(|| numbers.into_iter().step_by(2).collect())
}

#[cfg(test)]
mod tests {
    use super::numbers_of_objects;

    #[test]
    fn the_list_has_a_number_and_a_place_for_each_object() {
        let data = b"7 0 8 3\n42 << >>";
        assert_eq!(numbers_of_objects(data, 2, 8), Some(vec![7, 8]));
        assert_eq!(numbers_of_objects(b"7 0 8 6<< >> << >>", 2, 7), Some(vec![7, 8]), "no space after it");
        assert_eq!(numbers_of_objects(b"", 0, 0), Some(vec![]));
        for (count, first) in [(1, 8), (3, 8), (0, 8), (2, 4), (2, 0), (2, 11), (2, 99)] {
            assert_eq!(numbers_of_objects(data, count, first), None, "{count} objects from {first}");
        }
        assert_eq!(numbers_of_objects(b"7 0 8 13 << >>", 2, 7), None, "a number cut in two");
    }
}
