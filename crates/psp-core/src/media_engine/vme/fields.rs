//! The fields of one word of the configuration. See docs/hardware/vme.md#fields

use crate::fault::Fault;

pub(super) const DEVICE: &str = "VME configuration";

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
