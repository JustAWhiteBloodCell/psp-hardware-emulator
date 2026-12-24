//! The DMA channel that copies memory. See docs/hardware/dma.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "DMA copy";

/// The registers of the channel.
pub struct Channel;

/// The interrupt registers of the channel.
pub struct Interrupts;

#[must_use]
pub fn new() -> (Channel, Interrupts) {
    (Channel, Interrupts)
}

impl Device for Channel {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_register(offset))
    }
}

impl Device for Interrupts {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_register(offset))
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
