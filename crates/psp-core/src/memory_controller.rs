//! The controller of the main memory. See docs/hardware/memory-controller.md.

use crate::{device::Device, fault::Fault, memory::Memory};

#[derive(Default)]
pub struct MemoryController {}

impl Device for MemoryController {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_register(offset))
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: "memory controller",
        offset,
    }
}
