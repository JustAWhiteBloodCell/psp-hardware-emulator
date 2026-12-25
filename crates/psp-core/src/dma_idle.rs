//! The DMA channel that we can only stop. See docs/hardware/dma.md#emulation-of-channel-3.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{StateError, StateFile},
};

const CONFIGURATION: u32 = 0x10;

/// A channel with this name in its faults.
pub struct IdleChannel(pub &'static str);

impl IdleChannel {
    fn check_register(&self, offset: u32) -> Result<(), Fault> {
        if offset == CONFIGURATION {
            Ok(())
        } else {
            Err(Fault::Register {
                device: self.0,
                offset,
            })
        }
    }
}

impl Device for IdleChannel {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.check_register(offset)?;
        Ok(0)
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        self.check_register(offset)?;
        if value == 0 {
            Ok(())
        } else {
            Err(Fault::Unsupported {
                device: self.0,
                what: "the configuration",
                value,
            })
        }
    }

    fn state(&mut self, _: &mut StateFile<'_>) -> Result<(), StateError> {
        // It has a name and no registers.
        let Self(_) = self;
        Ok(())
    }
}
