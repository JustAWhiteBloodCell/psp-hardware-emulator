//! Moves words between the DMA controller and its devices. See docs/hardware/dma-controller.md.

use super::Machine;
use crate::{access::Access, address::PhysAddr, dma_controller::Transfer, fault::Fault};

impl Machine {
    /// Moves one word if a device requests it.
    pub(super) fn move_dma_word(&mut self) -> Result<(), Fault> {
        let requests =
            self.audio.borrow().dma_requests() | self.kept.memory_stick.borrow().dma_requests();
        if requests == 0 {
            return Ok(());
        }
        let mut controller = self.dma_controller.borrow_mut();
        let transfer = controller.next(requests, &self.bus.memory)?;
        // An address can be a register of the controller itself.
        drop(controller);
        let Some(transfer) = transfer else {
            return Ok(());
        };
        let (destination, value) = match transfer {
            Transfer::ToDevice { destination, value } => (destination, value),
            Transfer::ToMemory {
                source,
                destination,
            } => (destination, self.bus.read32(PhysAddr(source))?),
        };
        self.bus.write32(PhysAddr(destination), value)?;
        self.bus.find_next_event();
        Ok(())
    }
}
