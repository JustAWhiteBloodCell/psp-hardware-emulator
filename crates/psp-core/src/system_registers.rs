//! Reset, clocks and I/O enable. See docs/hardware/sysreg.md.

use crate::{device::Device, fault::Fault, memory::Memory};

pub struct SystemRegisters;

impl SystemRegisters {
    pub fn new(_chip_version: u8) -> Self {
        Self
    }

    pub fn take_cpu_reset(&mut self) -> bool {
        false
    }
}

impl Device for SystemRegisters {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
