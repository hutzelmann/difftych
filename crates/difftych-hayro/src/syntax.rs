//! Whether a content stream can be read to its end.
//!
//! hayro stops at the first wrong path operator, leaves out other wrong ones and says nothing of
//! either. So each content is read here a second time, only to see whether every operator is known
//! and has the operands it needs.

use hayro_interpret::hayro_syntax::content::{Instruction, UntypedIter};
use hayro_interpret::hayro_syntax::object::Object;

use crate::packing::State;

/// Added after the content. When the reader does not arrive at it, it stopped before the end.
const END: &[u8] = b"\ndifftych-end";

/// What a content refers to by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Font,
    XObject,
    Pattern,
    State,
    Shading,
    ColorSpace,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Use {
    pub(crate) kind: Kind,
    pub(crate) name: Vec<u8>,
    pub(crate) times: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Syntax {
    /// The bytes of the content after unpacking.
    pub(crate) length: usize,
    /// Something cannot be understood, so a part of the content is missing.
    pub(crate) unread: bool,
    /// The same, or operators that come in pairs do not. hayro reads all of such a content, but it
    /// can be a sign that something is gone.
    pub(crate) faulty: bool,
    /// An image that stands in the content itself is damaged.
    pub(crate) bad_image: bool,
    /// Each once, in the order of their first use.
    pub(crate) uses: Vec<Use>,
}

/// `data` is the content after unpacking.
pub(crate) fn read(data: &[u8]) -> Syntax {
    let mut syntax = Syntax { length: data.len(), ..Syntax::default() };
    let data = [data, END].concat();
    let mut nesting = Nesting::default();
    let mut operators = UntypedIter::new(&data);
    loop {
        let Some(instruction) = operators.next() else {
            syntax.unread = true;
            syntax.faulty = true;
            return syntax;
        };
        let name: &[u8] = instruction.operator;
        if name == &END[1..] {
            // Operands without an operator are left over when one was cut off.
            syntax.unread |= instruction.operands().next().is_some();
            syntax.faulty |= syntax.unread || !nesting.is_closed();
            return syntax;
        }
        let known = operands(name).map(|expected| fits(expected, &instruction));
        syntax.faulty |= !nesting.follow(name);
        syntax.unread |= !known.unwrap_or(nesting.compatible > 0);
        syntax.bad_image |= name == b"BI"
            && instruction
                .operands()
                .any(|image| matches!(image, Object::Stream(image) if State::of(image) > State::Unproven));
        if let Some((kind, name)) = used(name, &instruction) {
            match syntax.uses.iter_mut().find(|known| known.kind == kind && known.name == name) {
                Some(known) => known.times += 1,
                None => syntax.uses.push(Use { kind, name, times: 1 }),
            }
        }
    }
}

/// The operands of an operator, a letter for each: `n` a number, `s` a string, `a` an array, `N` a
/// name, `?` anything. `*` stands for any number of anything. `None` for an unknown operator.
fn operands(operator: &[u8]) -> Option<&'static [u8]> {
    Some(match operator {
        b"b" | b"B" | b"b*" | b"B*" | b"BT" | b"ET" | b"BX" | b"EX" | b"EMC" | b"f" | b"F" | b"f*" | b"h"
        | b"n" | b"q" | b"Q" | b"s" | b"S" | b"T*" | b"W" | b"W*" => b"",
        b"g" | b"G" | b"i" | b"j" | b"J" | b"M" | b"Tc" | b"TL" | b"Tr" | b"Ts" | b"Tw" | b"Tz" | b"w" => {
            b"n"
        }
        b"d0" | b"l" | b"m" | b"Td" | b"TD" => b"nn",
        b"rg" | b"RG" => b"nnn",
        b"k" | b"K" | b"re" | b"v" | b"y" => b"nnnn",
        b"c" | b"cm" | b"d1" | b"Tm" => b"nnnnnn",
        b"BMC" | b"cs" | b"CS" | b"Do" | b"gs" | b"MP" | b"ri" | b"sh" => b"N",
        b"BDC" | b"DP" => b"N?",
        b"Tf" => b"Nn",
        b"Tj" | b"'" => b"s",
        b"\"" => b"nns",
        b"TJ" => b"a",
        b"d" => b"an",
        // hayro gives the whole image as the operand.
        b"BI" => b"?",
        b"sc" | b"SC" | b"scn" | b"SCN" => b"*",
        _ => return None,
    })
}

fn fits(expected: &[u8], instruction: &Instruction<'_, '_>) -> bool {
    if expected == b"*" {
        return instruction.operands().next().is_some();
    }
    let mut found = instruction.operands();
    let fit = expected.iter().all(|kind| {
        found.next().is_some_and(|operand| match kind {
            b'n' => matches!(operand, Object::Number(_)),
            b's' => matches!(operand, Object::String(_)),
            b'a' => matches!(operand, Object::Array(_)),
            b'N' => matches!(operand, Object::Name(_)),
            _ => true,
        })
    });
    fit && found.next().is_none()
}

fn used(operator: &[u8], instruction: &Instruction<'_, '_>) -> Option<(Kind, Vec<u8>)> {
    let kind = match operator {
        b"Tf" => Kind::Font,
        b"Do" => Kind::XObject,
        b"gs" => Kind::State,
        b"sh" => Kind::Shading,
        b"cs" | b"CS" => Kind::ColorSpace,
        b"scn" | b"SCN" => Kind::Pattern,
        _ => return None,
    };
    let names = instruction.operands().filter_map(|operand| match operand {
        Object::Name(name) => Some(name.as_ref().to_vec()),
        _ => None,
    });
    names.last().map(|name| (kind, name))
}

/// Operators that come in pairs.
#[derive(Default)]
struct Nesting {
    states: usize,
    text: bool,
    /// Between BX and EX unknown operators are allowed.
    compatible: usize,
}

impl Nesting {
    /// Whether the operator may stand here.
    fn follow(&mut self, operator: &[u8]) -> bool {
        let less = |depth: &mut usize| {
            let open = *depth > 0;
            *depth = depth.saturating_sub(1);
            open
        };
        match operator {
            b"q" => self.states += 1,
            b"Q" => return less(&mut self.states),
            b"BX" => self.compatible += 1,
            b"EX" => return less(&mut self.compatible),
            b"BT" => return !std::mem::replace(&mut self.text, true),
            b"ET" => return std::mem::replace(&mut self.text, false),
            _ => {}
        }
        true
    }

    const fn is_closed(&self) -> bool {
        self.states == 0 && !self.text
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Use, read};

    #[test]
    fn a_content_without_a_fault_is_whole() {
        for content in [
            "",
            "  % only a comment",
            "q 1 0 0 1 5 5 cm 0 0 9 9 re W* n /Im Do Q",
            "BT /F1 9 Tf [(a) -20 (b)] TJ T* (c) ' 1 2 (d) \" ET",
            "/Span << /Lang (en) >> BDC EMC [3 2] 0 d 0.5 .5 -.5 scn /P1 scn",
            "BX 1 2 future EX",
            "q BI /W 1 /H 1 /CS /G /BPC 8 ID a EI Q",
        ] {
            assert!(!read(content.as_bytes()).faulty, "{content}");
        }
    }

    #[test]
    fn a_fault_is_found_wherever_reading_stops_or_leaves_something_out() {
        for content in [
            "70 10 v h f",
            "re f",
            "(text) 2 3 4 re f",
            "1.2.3 +-4 5 6 re f",
            ") ) >> 0 0 9 9 re f",
            "(never closed",
            "BI /W 4 /H 4 /CS /G /BPC 8 ID abc",
            "1 2 foo",
            "BT /F1 Tf ET",
            "BT (a) 0 -12 Td ET",
            "BT (a) Tj",
            "(a) Tj ET",
            "q 0 0 9 9 re f",
            "0 0 9 9 re f Q",
            "0 0 9 9",
        ] {
            assert!(read(content.as_bytes()).faulty, "{content}");
        }
    }

    #[test]
    fn pairs_that_are_not_closed_leave_nothing_out() {
        for content in ["q 0 0 9 9 re f", "0 0 9 9 re f Q", "BT (a) Tj", "(a) Tj ET", "BT BT ET", "BX", "EX"]
        {
            assert!(!read(content.as_bytes()).unread, "{content}");
        }
        for content in ["q re f", "1 2 foo Q", "BT (a)", "q (never closed"] {
            assert!(read(content.as_bytes()).unread, "{content}");
        }
    }

    #[test]
    fn names_are_listed_once_and_counted() {
        let uses = read(b"/A gs /F 9 Tf /F 8 Tf 1 0 0 /P scn /A Do").uses;
        let expected =
            [(Kind::State, "A", 1), (Kind::Font, "F", 2), (Kind::Pattern, "P", 1), (Kind::XObject, "A", 1)];
        assert_eq!(uses, expected.map(|(kind, name, times)| Use { kind, name: name.into(), times }));
    }
}
