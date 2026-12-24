//! The Memory Stick controller. See docs/hardware/memory-stick.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "Memory Stick controller";

#[derive(Default)]
pub struct MemoryStick {}

impl Device for MemoryStick {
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
