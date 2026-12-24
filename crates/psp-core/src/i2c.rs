//! The I2C port. See docs/hardware/i2c.md.

use crate::{clock_generator::ClockGenerator, device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "I2C";

pub struct I2c {}

impl I2c {
    pub fn new(_clock: ClockGenerator) -> Self {
        Self {}
    }
}

impl Device for I2c {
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
