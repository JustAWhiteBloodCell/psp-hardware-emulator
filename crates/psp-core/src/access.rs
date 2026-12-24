//! What a CPU can do with the memory and the devices. See docs/design.md.

use crate::{address::PhysAddr, fault::Fault};

/// The two CPUs see different memory and devices, so each one has its own implementation.
pub trait Access {
    fn read8(&mut self, at: PhysAddr) -> Result<u8, Fault>;
    fn read16(&mut self, at: PhysAddr) -> Result<u16, Fault>;
    fn read32(&mut self, at: PhysAddr) -> Result<u32, Fault>;
    fn write8(&mut self, at: PhysAddr, value: u8) -> Result<(), Fault>;
    fn write16(&mut self, at: PhysAddr, value: u16) -> Result<(), Fault>;
    fn write32(&mut self, at: PhysAddr, value: u32) -> Result<(), Fault>;
}
