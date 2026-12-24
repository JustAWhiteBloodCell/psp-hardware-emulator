//! The general input and output pins. See docs/hardware/gpio.md.

use crate::{device::Device, fault::Fault, memory::Memory};

pub struct Gpio;

impl Gpio {
    pub fn new(_inputs: u32) -> Self {
        Self
    }
}

impl Device for Gpio {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
