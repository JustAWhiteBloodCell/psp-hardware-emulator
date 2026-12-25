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
/// A picture of 480 x 272 pixels without compression has 191 KiB. This is our limit for one.
const MAXIMUM_USED: usize = 1 << 20;

/// The unit reads each byte when it needs it. We do not know how much the hardware reads earlier.
#[derive(Default)]
pub struct Input {
    /// The registers.
    window: u32,
    /// This has an effect only on the addresses of pictures, and we do not emulate them.
    memory_mode: u32,
    address: u32,
    blocks: u32,
    /// The address at the start. The registers can already have the next one.
    base: u32,
    /// The offset of the next byte.
    next: u32,
    end: u32,
    /// All bytes that the unit used after the last picture. The decoder gets them.
    used: Vec<u8>,
    /// The place of the first byte of the last part in `used`.
    part: u32,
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
        self.base = self.first_address();
        self.next = 0;
        self.end = self.blocks << BLOCK_SHIFT;
    }

    /// The next byte, or nothing at the end.
    pub fn look(&self, bus: &mut impl Access) -> Result<Option<u8>, Fault> {
        self.look_at(0, bus)
    }

    /// The byte that comes `offset` bytes after the next one.
    pub fn look_at(&self, offset: u32, bus: &mut impl Access) -> Result<Option<u8>, Fault> {
        let place = self.next + offset;
        if place >= self.end {
            return Ok(None);
        }
        bus.read8(PhysAddr(self.base.wrapping_add(place))).map(Some)
    }

    /// The byte must come from `look`.
    pub fn advance(&mut self, byte: u8) -> Result<(), Fault> {
        self.next += 1;
        self.used.push(byte);
        known(
            self.used.len() <= MAXIMUM_USED,
            "a picture with the number of bytes",
            self.used.len() as u32,
        )
    }

    /// The next byte is the first one of a part.
    pub fn mark_part(&mut self) {
        self.part = self.used.len() as u32;
    }

    pub fn last_part(&self) -> &[u8] {
        self.used.get(self.part as usize..).unwrap_or(&[])
    }

    fn first_address(&self) -> u32 {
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
            base,
            next,
            end,
            used,
            part,
        } = self;
        section.value(window)?;
        section.value(memory_mode)?;
        section.value(address)?;
        section.value(blocks)?;
        section.value(base)?;
        section.value(next)?;
        section.value(end)?;
        section.list(used, MAXIMUM_USED)?;
        section.value(part)?;
        section.check(*part as usize <= used.len(), "a part of the video data")?;
        section.check(*memory_mode <= 1, "a memory mode of the video unit")?;
        section.check(*window & !WINDOW_BITS == 0, "a window of the video unit")?;
        section.check(*address <= ADDRESS_BITS, "an address of the video unit")?;
        let has_size = *blocks < MAXIMUM_BLOCKS && *end < MAXIMUM_BLOCKS << BLOCK_SHIFT;
        section.check(has_size && *next <= *end, "a size of the video data")
    }
}
