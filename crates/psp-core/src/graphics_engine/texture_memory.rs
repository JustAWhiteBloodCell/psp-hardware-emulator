//! Textures that go past the end of the graphics memory.
//! See docs/hardware/graphics-memory.md#second-range.

use crate::{address::PhysAddr, fault::Fault, memory::Memory};
use std::{borrow::Cow, ops::Range};

const START: u32 = 0x0400_0000;
/// The end of the first range, and the start of the second one.
const END: u32 = 0x0420_0000;
const SIZE: u32 = END - START;
/// The second range changes these address bits, because the address translation is off.
const CHANGED_BITS: u32 = 0x600;
/// The addresses with the same number of bytes that contain all changes.
const BLOCK: u32 = 0x800;

/// The bytes of a texture. A texture can start in the first range and end in the second one.
pub fn read(memory: &Memory, at: PhysAddr, size: usize) -> Result<Cow<'_, [u8]>, Fault> {
    let result = memory.slice(at, size);
    if result.is_ok() || !(START..END).contains(&at.0) || size > (SIZE + END - at.0) as usize {
        return result.map(Cow::Borrowed);
    }
    let first = (END - at.0) as usize;
    let mut bytes = memory.slice(at, first)?.to_vec();
    // All changed bits are above the bits of a part.
    let part = 1 << CHANGED_BITS.trailing_zeros();
    for offset in (0..(size - first) as u32).step_by(part) {
        let from = PhysAddr(START + (offset ^ CHANGED_BITS));
        let length = part.min(size - bytes.len());
        bytes.extend_from_slice(memory.slice(from, length)?);
    }
    Ok(Cow::Owned(bytes))
}

/// The part of the first range that these addresses read through the second one.
pub(super) fn in_second_range(area: &Range<u64>) -> Option<Range<u64>> {
    let is_crossing = (u64::from(START)..u64::from(END)).contains(&area.start);
    let size = area.end.checked_sub(END.into()).filter(|_| is_crossing)?;
    let start = u64::from(START);
    Some(start..start + size.next_multiple_of(BLOCK.into()))
}
