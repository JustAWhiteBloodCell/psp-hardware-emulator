//! The unit has its own form of an address. See docs/hardware/video-decoder.md#input-data

use super::unsupported;
use crate::fault::Fault;

const IN_WINDOW: u32 = 1 << 18;
const BITS: u32 = (IN_WINDOW << 1) - 1;
/// The unit counts the memory in blocks of 16 bytes.
const BLOCK_SHIFT: u32 = 4;
const WINDOW_SHIFT: u32 = 6;

pub fn is_known(value: u32) -> bool {
    value <= BITS
}

pub fn check(value: u32, what: &'static str) -> Result<(), Fault> {
    if is_known(value) {
        Ok(())
    } else {
        Err(unsupported(what, value))
    }
}

/// The address is in the window of the main RAM or in the local RAM.
pub fn physical(value: u32, window: u32) -> u32 {
    // The bits of the register are not in the sequence of the address.
    let blocks = value & 0x3_001F | value >> 1 & 0x7FE0 | (value & 1 << 5) << 10;
    let offset = blocks << BLOCK_SHIFT;
    if value & IN_WINDOW == 0 {
        offset
    } else {
        window << WINDOW_SHIFT | offset
    }
}
