//! The inputs and outputs of a run in the memory. See docs/hardware/vme.md#run

use super::{
    addresses::Generator,
    element::Source,
    fields::{DEVICE, ELEMENTS},
    memory::{BUFFER, GROUP},
    program::Loops,
};
use crate::fault::Fault;

/// A generator, and the address of the first word of its buffer.
pub(super) struct Port {
    base: u32,
    pub(super) generator: Generator,
}

impl Port {
    pub(super) fn output(buffer: usize, generator: Generator) -> Self {
        Self::new(0, buffer, generator)
    }

    /// Returns nothing if the generator of the buffer has no work.
    pub(super) fn input(loops: &Loops, source: Source) -> Option<Self> {
        let (group, buffer, generators) = match source {
            Source::Front(buffer) => (GROUP, buffer, &loops.fronts),
            Source::Back(buffer) => (0, buffer, &loops.backs),
            Source::Element(_) => return None,
        };
        Some(Self::new(group, buffer, generators[buffer]?))
    }

    fn new(group: u32, buffer: usize, generator: Generator) -> Self {
        Self {
            base: group + BUFFER * buffer as u32,
            generator,
        }
    }

    pub(super) fn address(&self, turn: u32) -> Result<u32, Fault> {
        let address = self.generator.address(turn);
        if address < BUFFER {
            Ok(self.base + address)
        } else {
            Err(unsupported("an address after the buffer", address))
        }
    }
}

/// The smallest number of turns between a write and a read of the same word that the program uses.
/// We do not know the delays of the VME, so an earlier read is a fault.
const DELAY: u32 = 5;

pub(super) struct Written {
    /// The last turn, plus 1, that wrote each word of the first group.
    turns: Vec<u32>,
    delay: u32,
}

impl Written {
    /// The output of a chain is as much later as the inputs of its last element.
    pub(super) fn new(latest_start: u32) -> Self {
        Self {
            turns: vec![0; ELEMENTS * BUFFER as usize],
            delay: DELAY + latest_start,
        }
    }

    pub(super) fn add(&mut self, address: u32, turn: u32) {
        if let Some(last) = self.turns.get_mut(address as usize) {
            *last = turn + 1;
        }
    }

    pub(super) fn check(&self, address: u32, turn: u32) -> Result<(), Fault> {
        match self.turns.get(address as usize) {
            Some(&last @ 1..) if turn + 1 < last + self.delay => {
                let what = "an early read after a write of the word";
                Err(unsupported(what, address))
            }
            Some(_) | None => Ok(()),
        }
    }
}

pub(super) fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
