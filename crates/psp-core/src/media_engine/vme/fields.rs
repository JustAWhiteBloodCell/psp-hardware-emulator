//! The words of a configuration and their fields. See docs/hardware/vme.md#fields

use super::element::Element;
use crate::fault::Fault;

pub(super) const DEVICE: &str = "VME configuration";
/// The elements with an output. Element N has buffer N for it.
pub(super) const ELEMENTS: usize = 4;
/// Elements 4 to 7 have no output, but other elements can use their results.
pub(super) const ALL_ELEMENTS: usize = 8;
/// Each element has two constants.
const CONSTANTS: u32 = 0x20;
const GENERATORS: u32 = 0x84;

/// A word that knows its place, so that a fault can tell it.
#[derive(Clone, Copy)]
pub(super) struct Word {
    pub(super) offset: u32,
    pub(super) value: u32,
}

impl Word {
    pub(super) fn bits(self, first: u32, count: u32) -> u32 {
        self.value >> first & ((1 << count) - 1)
    }

    pub(super) fn bit(self, number: u32) -> bool {
        self.bits(number, 1) == 1
    }

    /// The program never changes these bits, so we do not know their function.
    pub(super) fn require(self, mask: u32, expected: u32) -> Result<(), Fault> {
        self.check(self.value & mask == expected, "a bit")
    }

    pub(super) fn check(self, is_known: bool, what: &'static str) -> Result<(), Fault> {
        if is_known {
            Ok(())
        } else {
            Err(self.fault(what))
        }
    }

    pub(super) fn fault(self, what: &'static str) -> Fault {
        Fault::Field {
            device: DEVICE,
            what,
            offset: self.offset,
            value: self.value,
        }
    }
}

/// All words of a configuration.
pub(super) struct Words<'a>(pub(super) &'a [u32]);

impl Words<'_> {
    pub(super) fn get(&self, offset: u32) -> Word {
        Word {
            offset,
            // The configuration has all offsets of this module.
            value: self.0.get(offset as usize / 4).copied().unwrap_or(0),
        }
    }

    /// The words of the generator for the front input, the back input or the output.
    pub(super) fn generator(&self, buffer: u32, kind: u32) -> [Word; 6] {
        let first = GENERATORS + 24 * (3 * buffer + kind);
        std::array::from_fn(|index| self.get(first + 4 * index as u32))
    }

    pub(super) fn elements(&self) -> Result<[Element; ALL_ELEMENTS], Fault> {
        let mut elements = [Element::NOTHING; ALL_ELEMENTS];
        for (index, element) in (0..).zip(&mut elements) {
            let first = CONSTANTS + 8 * index;
            let constants = [first, first + 4].map(|offset| self.get(offset));
            *element = Element::new(self.get(4 * index), constants)?;
        }
        Ok(elements)
    }
}
