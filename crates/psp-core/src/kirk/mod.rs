//! The cryptographic device. See docs/hardware/kirk.md.

pub mod keys;

use crate::{device::Device, fault::Fault, memory::Memory};
use keys::Keys;

pub struct Kirk;

impl Kirk {
    pub fn new(_keys: Keys, _random_seed: [u8; 32]) -> Self {
        Self
    }
}

impl Device for Kirk {
    fn read(&mut self, _offset: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _offset: u32, _value: u32, _memory: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
