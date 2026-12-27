//! Finds the decoded instructions of one page quickly. See docs/design.md#the-page-of-a-run

use super::{
    Decoded,
    fast::{FastMemory, physical},
};
use crate::address::VirtAddr;

/// The page of the present code. It is valid only during one run of the fast part.
/// See docs/design.md#the-page-of-a-run
pub(super) struct CodePage {
    first_address: u32,
    first_entry: usize,
}

impl CodePage {
    /// The bits of an address that select an instruction in its page.
    const INSTRUCTION: u32 = 0xFFC;
    /// The memory has no entries with these numbers.
    pub const NONE: Self = Self {
        first_address: 0,
        first_entry: usize::MAX / 2,
    };

    #[inline]
    pub fn decoded(
        &mut self,
        pc: VirtAddr,
        is_kernel: bool,
        memory: &mut impl FastMemory,
    ) -> Option<Decoded> {
        if (pc.0 ^ self.first_address) & !Self::INSTRUCTION == 0 {
            let instruction = (pc.0 & Self::INSTRUCTION) as usize / 4;
            let kept = memory.entry(self.first_entry + instruction);
            if !kept.is_empty() {
                return Some(kept);
            }
        }
        self.find(pc, is_kernel, memory)
    }

    /// The entries of the present page can go to a new page only here.
    #[inline(never)]
    fn find(
        &mut self,
        pc: VirtAddr,
        is_kernel: bool,
        memory: &mut impl FastMemory,
    ) -> Option<Decoded> {
        let at = physical(pc, 4, is_kernel)?;
        let decoded = memory.decoded(at)?;
        *self = Self {
            first_address: pc.0 & !Self::INSTRUCTION,
            first_entry: memory.first_entry(at)?,
        };
        Some(decoded)
    }
}
