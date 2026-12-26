//! See docs/hardware/media-engine.md#private-registers

use super::vme::Vme;
use crate::{
    address::PhysAddr,
    bus::Bus,
    device::Device,
    fault::Fault,
    interrupt_controller::InterruptController,
    memory::Memory,
    memory_protection::MemoryProtection,
    processor::Processor,
    saved_state::{SectionId, StateError, StateFile},
    system_registers::{self, SystemRegisters},
};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "Media Engine";
/// The offset of the first register of `Link` in the system registers.
const LINK: u32 = 0x44;

pub(super) fn attach(
    bus: &mut Bus,
    interrupts: &Rc<RefCell<InterruptController>>,
    registers: &Rc<RefCell<SystemRegisters>>,
    vme: &Vme,
) -> Rc<RefCell<Register>> {
    let protection = Box::new(MemoryProtection::new(Processor::MediaEngine));
    bus.attach(PhysAddr(0x1C00_0000), 0x48, protection);
    let link = Box::new(Link(registers.clone()));
    bus.attach(PhysAddr(0x1C10_0000 + LINK), 8, link);
    let clocks = Box::new(Register::new("the bus clock bits", 0x0007_FFFF));
    bus.attach(PhysAddr(0x1C10_0050), 4, clocks);
    let clock_ratio = Rc::new(RefCell::new(Register {
        other_value: Some(0xBC20_0020),
        ..Register::new("the clock frequency", 0x01FF_01FF)
    }));
    bus.attach(PhysAddr(0x1C20_0000), 4, Box::new(clock_ratio.clone()));
    bus.attach(PhysAddr(0x1C30_0000), 0x30, Box::new(interrupts.clone()));
    vme.attach(bus);
    clock_ratio
}

/// The interrupt and the semaphore are shared, but they must know who writes.
struct Link(Rc<RefCell<SystemRegisters>>);

impl Device for Link {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.0.borrow_mut().read(LINK + offset)
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let mut registers = self.0.borrow_mut();
        registers.write_from(Processor::MediaEngine, LINK + offset, value)
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        // The main bus has a slot for all system registers.
        let Self(_) = self;
        file.saved_by(system_registers::DEVICE);
        Ok(())
    }
}

/// One register that keeps its value.
pub(super) struct Register {
    name: &'static str,
    bits: u32,
    /// See docs/hardware/media-engine.md#emulation
    other_value: Option<u32>,
    pub value: u32,
}

impl Register {
    fn new(name: &'static str, bits: u32) -> Self {
        Self {
            name,
            bits,
            other_value: None,
            value: 0,
        }
    }
}

impl Device for Register {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(self.value)
    }

    fn write(&mut self, _: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let unknown = value & !self.bits;
        if unknown != 0 && self.other_value != Some(value) {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: self.name,
                value: unknown,
            });
        }
        self.value = value & self.bits;
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: self.name,
            version: 1,
        };
        let Self {
            // The name of the section.
            name: _,
            // The construction gives them.
            bits: _,
            other_value: _,
            value,
        } = self;
        file.section(id, |section| section.value(value))
    }
}
