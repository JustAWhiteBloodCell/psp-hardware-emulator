use crate::{address::PhysAddr, device::Device, fault::Fault, memory::Memory};

/// Sends each access to memory or to a device.
pub struct Bus {
    pub memory: Memory,
}

impl Bus {
    pub fn new(memory: Memory) -> Self {
        Self { memory }
    }

    pub fn attach(&mut self, _base: PhysAddr, _size: u32, _device: Box<dyn Device>) {}

    pub fn read8(&mut self, at: PhysAddr) -> Result<u8, Fault> {
        Err(Fault::Unmapped(at))
    }

    pub fn read16(&mut self, at: PhysAddr) -> Result<u16, Fault> {
        Err(Fault::Unmapped(at))
    }

    pub fn read32(&mut self, at: PhysAddr) -> Result<u32, Fault> {
        Err(Fault::Unmapped(at))
    }

    pub fn write8(&mut self, at: PhysAddr, _value: u8) -> Result<(), Fault> {
        Err(Fault::Unmapped(at))
    }

    pub fn write16(&mut self, at: PhysAddr, _value: u16) -> Result<(), Fault> {
        Err(Fault::Unmapped(at))
    }

    pub fn write32(&mut self, at: PhysAddr, _value: u32) -> Result<(), Fault> {
        Err(Fault::Unmapped(at))
    }
}
