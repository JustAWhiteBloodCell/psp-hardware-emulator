//! Reads the bytes of a texture. See docs/hardware/graphics-memory.md#second-range and
//! docs/hardware/graphics-engine.md#texture-without-memory.

use super::state::State;
use crate::{address::PhysAddr, fault::Fault, memory::Memory};
use std::borrow::Cow;

/// The bytes of a texture. It can start in one range and end in the next one. If it starts at an
/// address without memory, all its bytes are 0.
pub fn read(memory: &Memory, at: PhysAddr, size: usize) -> Result<Cow<'_, [u8]>, Fault> {
    if has_memory(memory, at) {
        memory.read_range(at, size)
    } else {
        Ok(Cow::Owned(vec![0; size]))
    }
}

/// The addresses of the levels without memory that a draw with this state uses.
pub(super) fn levels_without_memory(
    state: &State,
    memory: &Memory,
) -> impl Iterator<Item = PhysAddr> {
    let texture = state.texture().filter(|_| state.clear().is_none());
    let levels = texture.into_iter().flat_map(|it| 0..=it.last_used_level());
    levels
        .map(|number| state.texture_level(number as u8).address)
        .filter(|&at| !has_memory(memory, at))
}

fn has_memory(memory: &Memory, at: PhysAddr) -> bool {
    memory.read_range(at, 1).is_ok()
}
