//! One part of a DMA copy, as in the ARM PL080. See docs/hardware/dma.md#channel.

use crate::{
    address::PhysAddr,
    fault::Fault,
    memory::{Memory, check_alignment},
    saved_state::{Section, StateError, Value},
};

/// The interrupt of all channels.
pub(crate) const LINE: u64 = 1 << 21;

pub(crate) const CONFIGURATION: u32 = 0x10;
pub(crate) const ENABLE: u32 = 1;
/// The start bit, and the bits that let the channel send its two interrupts.
pub(crate) const START: u32 = 0xC001;

/// A list with more descriptors probably has no end.
pub(crate) const DESCRIPTOR_LIMIT: usize = 0x1_0000;

/// Marks an address that a user program gave. See docs/hardware/dma.md#addresses
const USER: u32 = 1 << 30;

pub(crate) const COUNT_BITS: u32 = 0xFFF;
pub(crate) const BURST_BITS: u32 = 0x3F << 12;
pub(crate) const INTERRUPT_AT_END: u32 = 1 << 31;

/// A channel has these four registers, and a list in memory has the same four words.
#[derive(Default)]
pub(crate) struct Descriptor {
    pub source: u32,
    pub destination: u32,
    pub next: u32,
    pub control: u32,
}

impl Descriptor {
    pub fn load(at: u32, memory: &Memory) -> Result<Self, Fault> {
        check_alignment(PhysAddr(at), 4)?;
        let word = |index: u32| {
            memory
                .read(PhysAddr(at.wrapping_add(4 * index)))
                .map(u32::from_le_bytes)
        };
        Ok(Self {
            source: word(0)?,
            destination: word(1)?,
            next: word(2)?,
            control: word(3)?,
        })
    }

    pub fn register(&mut self, offset: u32) -> Option<&mut u32> {
        match offset {
            0x00 => Some(&mut self.source),
            0x04 => Some(&mut self.destination),
            0x08 => Some(&mut self.next),
            0x0C => Some(&mut self.control),
            _ => None,
        }
    }
}

impl Value for Descriptor {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            source,
            destination,
            next,
            control,
        } = self;
        section.value(source)?;
        section.value(destination)?;
        section.value(next)?;
        section.value(control)
    }
}

pub(crate) fn physical(address: u32) -> PhysAddr {
    PhysAddr(address & !USER)
}
