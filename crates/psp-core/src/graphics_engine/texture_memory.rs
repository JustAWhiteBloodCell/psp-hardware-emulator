//! Textures can use the four ranges of the graphics memory.
//! See docs/hardware/graphics-memory.md#second-range.

use crate::{address::PhysAddr, fault::Fault, memory::Memory};
use std::borrow::Cow;

/// The bytes of a texture. It can start in one range and end in the next one.
pub fn read(memory: &Memory, at: PhysAddr, size: usize) -> Result<Cow<'_, [u8]>, Fault> {
    memory.read_range(at, size)
}
