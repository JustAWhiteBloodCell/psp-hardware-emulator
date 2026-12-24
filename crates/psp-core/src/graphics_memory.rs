//! The start registers of the graphics memory. See docs/hardware/graphics-memory.md.

use crate::{device::Device, fault::Fault, memory::Memory};

pub struct GraphicsMemory;

impl Device for GraphicsMemory {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
