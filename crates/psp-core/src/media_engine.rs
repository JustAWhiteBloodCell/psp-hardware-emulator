//! The second CPU and its private devices. See docs/hardware/media-engine.md.

use crate::{
    access::Access,
    address::PhysAddr,
    bus::Bus,
    cpu::{Cpu, Stop},
    fault::Fault,
    processor::Processor,
    system_registers::SystemRegisters,
};
use std::{cell::RefCell, rc::Rc};

pub struct MediaEngine {
    pub cpu: Cpu,
}

impl MediaEngine {
    pub fn new(_registers: Rc<RefCell<SystemRegisters>>) -> Self {
        Self {
            cpu: Cpu::new(Processor::MediaEngine),
        }
    }

    pub fn step(&mut self, _shared: &mut Bus) -> Result<(), Stop> {
        Ok(())
    }

    /// The memory and the devices as this CPU sees them.
    pub fn view<'a>(&'a mut self, shared: &'a mut Bus) -> View<'a> {
        View { shared }
    }
}

pub struct View<'a> {
    shared: &'a mut Bus,
}

impl Access for View<'_> {
    fn read8(&mut self, at: PhysAddr) -> Result<u8, Fault> {
        self.shared.read8(at)
    }

    fn read16(&mut self, at: PhysAddr) -> Result<u16, Fault> {
        self.shared.read16(at)
    }

    fn read32(&mut self, at: PhysAddr) -> Result<u32, Fault> {
        self.shared.read32(at)
    }

    fn write8(&mut self, at: PhysAddr, value: u8) -> Result<(), Fault> {
        self.shared.write8(at, value)
    }

    fn write16(&mut self, at: PhysAddr, value: u16) -> Result<(), Fault> {
        self.shared.write16(at, value)
    }

    fn write32(&mut self, at: PhysAddr, value: u32) -> Result<(), Fault> {
        self.shared.write32(at, value)
    }
}
