//! The data of a video in the memory. See docs/hardware/video-decoder.md#input-data

use super::unsupported;
use crate::{
    access::Access,
    address::PhysAddr,
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

/// The unit counts the memory in blocks of 16 bytes.
const BLOCK_SHIFT: u32 = 4;
const IN_WINDOW: u32 = 1 << 18;
const ADDRESS_BITS: u32 = (IN_WINDOW << 1) - 1;
/// The window has 4 MiB.
const MAXIMUM_BLOCKS: u32 = 1 << 18;
const WINDOW_BITS: u32 = 0x007F_0000;
const WINDOW_SHIFT: u32 = 6;

/// The unit reads each byte when it needs it. We do not know how much the hardware reads earlier.
#[derive(Default)]
pub struct Input {
    /// The registers.
    window: u32,
    /// This has an effect only on the addresses of pictures, and we do not emulate them.
    memory_mode: u32,
    address: u32,
    blocks: u32,
    /// The offset of the next byte.
    next: u32,
    end: u32,
}

impl Input {
    pub fn set_window(&mut self, value: u32) -> Result<(), Fault> {
        self.window = value;
        known(
            value & !WINDOW_BITS == 0,
            "the address of the memory window",
            value,
        )
    }

    /// 1.50 writes 1, and 2.50 writes 0.
    pub fn set_memory_mode(&mut self, value: u32) -> Result<(), Fault> {
        self.memory_mode = value;
        known(value <= 1, "the mode of the memory", value)
    }

    pub fn set_address(&mut self, value: u32) -> Result<(), Fault> {
        self.address = value;
        known(value <= ADDRESS_BITS, "the address of the data", value)
    }

    pub fn set_blocks(&mut self, value: u32) -> Result<(), Fault> {
        self.blocks = value;
        known(value < MAXIMUM_BLOCKS, "the number of data blocks", value)
    }

    pub fn start(&mut self) {
        self.next = 0;
        self.end = self.blocks << BLOCK_SHIFT;
    }

    /// The next byte, or nothing at the end.
    pub fn look(&self, bus: &mut impl Access) -> Result<Option<u8>, Fault> {
        if self.next == self.end {
            return Ok(None);
        }
        bus.read8(PhysAddr(self.base() + self.next)).map(Some)
    }

    /// Only after `look` gave a byte.
    pub fn advance(&mut self) {
        self.next += 1;
    }

    fn base(&self) -> u32 {
        // The bits of the register are not in the sequence of the address.
        let blocks =
            self.address & 0x3_001F | self.address >> 1 & 0x7FE0 | (self.address & 1 << 5) << 10;
        let offset = blocks << BLOCK_SHIFT;
        if self.address & IN_WINDOW == 0 {
            offset
        } else {
            self.window << WINDOW_SHIFT | offset
        }
    }
}

fn known(is_known: bool, what: &'static str, value: u32) -> Result<(), Fault> {
    if is_known {
        Ok(())
    } else {
        Err(unsupported(what, value))
    }
}

impl Value for Input {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            window,
            memory_mode,
            address,
            blocks,
            next,
            end,
        } = self;
        section.value(window)?;
        section.value(memory_mode)?;
        section.value(address)?;
        section.value(blocks)?;
        section.value(next)?;
        section.value(end)?;
        section.check(*memory_mode <= 1, "a memory mode of the video unit")?;
        section.check(*window & !WINDOW_BITS == 0, "a window of the video unit")?;
        section.check(*address <= ADDRESS_BITS, "an address of the video unit")?;
        let has_size = *blocks < MAXIMUM_BLOCKS && *end < MAXIMUM_BLOCKS << BLOCK_SHIFT;
        section.check(has_size && *next <= *end, "a size of the video data")
    }
}
