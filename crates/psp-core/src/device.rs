use std::{cell::RefCell, rc::Rc};

use crate::{fault::Fault, memory::Memory, warning::Warning};

/// One block of 32-bit registers. Offsets start at its base address.
pub trait Device {
    fn read(&mut self, offset: u32) -> Result<u32, Fault>;

    /// A write can start a copy, so it also receives the memory.
    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault>;

    /// The interrupt lines that are active now. Bit N is interrupt N of the PSP.
    fn interrupts(&self) -> u64 {
        0
    }

    /// The work that this device did not do since the start.
    fn warnings(&self) -> Vec<Warning> {
        Vec::new()
    }

    /// Time moves forward by this number of CPU cycles.
    fn advance(&mut self, _cycles: u32) {}
}

/// The machine keeps one handle, and the bus has the other one.
impl<T: Device> Device for Rc<RefCell<T>> {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.borrow_mut().read(offset)
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        self.borrow_mut().write(offset, value, memory)
    }

    fn interrupts(&self) -> u64 {
        self.borrow().interrupts()
    }

    fn warnings(&self) -> Vec<Warning> {
        self.borrow().warnings()
    }

    fn advance(&mut self, cycles: u32) {
        self.borrow_mut().advance(cycles);
    }
}
