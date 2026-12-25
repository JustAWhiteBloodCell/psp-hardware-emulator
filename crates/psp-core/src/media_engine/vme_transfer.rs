//! The work of the DMA of the VME. See docs/hardware/media-engine.md#dma-of-the-vme

use super::{
    MediaEngine,
    vme_dma::{require, unsupported},
    vme_memory::{BUFFER, GROUP, VmeMemory},
};
use crate::{address::PhysAddr, fault::Fault, memory::Memory};

#[derive(Clone, Copy)]
pub(super) enum Transfer {
    /// The load and the run of a configuration, which we do not have.
    Configuration,
    Fill {
        start: u32,
        count: u32,
        /// The bits of the register that selects more buffers.
        buffers: u32,
        value: u32,
    },
    CopyToVme {
        from: PhysAddr,
        start: u32,
        count: u32,
    },
}

impl MediaEngine {
    /// Does the transfer that the last instruction started.
    pub(super) fn run_vme_dma(&mut self, shared: &mut Memory) -> Result<(), Fault> {
        let transfer = self.vme_dma.borrow_mut().take_transfer()?;
        let Some(transfer) = transfer else {
            return Ok(());
        };
        match transfer {
            Transfer::Configuration => {}
            Transfer::Fill {
                start,
                count,
                buffers,
                value,
            } => fill_buffers(
                &mut self.vme_memory.borrow_mut(),
                (start, count),
                buffers,
                value,
            )?,
            Transfer::CopyToVme { from, start, count } => {
                self.copy_to_vme(shared, from, (start, count))?;
            }
        }
        self.vme_dma.borrow_mut().complete(&transfer);
        // The interrupt line changed without an access.
        self.private.find_next_event();
        Ok(())
    }

    fn copy_to_vme(
        &mut self,
        shared: &mut Memory,
        from: PhysAddr,
        (start, count): (u32, u32),
    ) -> Result<(), Fault> {
        for unit in 0..count {
            let at = PhysAddr(from.0 + 4 * unit);
            let value = u32::from_le_bytes(self.memory(at, shared)?.read(at)?);
            set_word(&mut self.vme_memory.borrow_mut(), start + unit, value)?;
        }
        Ok(())
    }
}

/// Fills the block, and the same block in each selected buffer.
fn fill_buffers(
    memory: &mut VmeMemory,
    (start, count): (u32, u32),
    buffers: u32,
    value: u32,
) -> Result<(), Fault> {
    let group = start / GROUP;
    if buffers != 0 {
        let is_in_first = start % GROUP + count <= BUFFER;
        let has_other_group = buffers & !(0xF << (4 * group)) != 0;
        let is_known = is_in_first && !has_other_group;
        require(is_known, "a fill of this block with the buffers", buffers)?;
    }
    let selected = buffers >> (4 * group) | 1;
    for buffer in (0..4).filter(|buffer| selected >> buffer & 1 != 0) {
        for unit in 0..count {
            set_word(memory, start + buffer * BUFFER + unit, value)?;
        }
    }
    Ok(())
}

fn set_word(memory: &mut VmeMemory, address: u32, value: u32) -> Result<(), Fault> {
    memory
        .set_word(address, value)
        .ok_or(unsupported("a word at the VME address", address))
}
