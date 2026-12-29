//! The work of the DMA of the VME. See docs/hardware/media-engine.md#dma-of-the-vme

use super::{
    configuration::Part,
    copy::{Copy, absent},
    dma::require,
    memory::{BUFFER, GROUP, VmeMemory},
};
use crate::{address::PhysAddr, fault::Fault, media_engine::MediaEngine, memory::Memory};

#[derive(Clone, Copy)]
pub(super) enum Transfer {
    Load(Part),
    /// The run after this load does nothing yet.
    LoadAndRun(PhysAddr),
    Run,
    SelectConfiguration,
    CopyConfiguration,
    Fill {
        start: u32,
        count: u32,
        /// The bits of the register that selects more buffers.
        buffers: u32,
        value: u32,
    },
    Copy(Copy),
}

impl MediaEngine {
    /// Does the transfer that the last instruction started.
    pub(in crate::media_engine) fn run_vme_dma(
        &mut self,
        shared: &mut Memory,
    ) -> Result<(), Fault> {
        let transfer = self.vme.dma.borrow_mut().take_transfer()?;
        let Some(transfer) = transfer else {
            return Ok(());
        };
        match transfer {
            Transfer::Load(part) => self.load_configuration(part, shared)?,
            Transfer::LoadAndRun(from) => {
                self.load_configuration(Part::complete(from), shared)?;
                self.vme.memory.borrow_mut().forget();
                self.vme.configurations.borrow_mut().select_other();
            }
            Transfer::Run => {
                let mut configurations = self.vme.configurations.borrow_mut();
                let program = configurations.program()?;
                program.run(&mut self.vme.memory.borrow_mut())?;
                self.vme
                    .dma
                    .borrow_mut()
                    .warn_of_guesses(&program.guesses());
                configurations.select_other();
            }
            Transfer::SelectConfiguration => self.vme.configurations.borrow_mut().select_other(),
            Transfer::CopyConfiguration => self.vme.configurations.borrow_mut().copy_other(),
            Transfer::Fill {
                start,
                count,
                buffers,
                value,
            } => fill_buffers(
                &mut self.vme.memory.borrow_mut(),
                (start, count),
                buffers,
                value,
            )?,
            Transfer::Copy(copy) => self.copy_vme(&copy, shared)?,
        }
        self.vme.dma.borrow_mut().complete(&transfer);
        // The interrupt line changed without an access.
        self.private.find_next_event();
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
            let address = start + buffer * BUFFER + unit;
            memory.set_word(address, value).ok_or(absent(address))?;
        }
    }
    Ok(())
}
