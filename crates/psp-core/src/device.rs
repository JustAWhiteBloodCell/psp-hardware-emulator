use std::{cell::RefCell, rc::Rc};

use crate::{
    fault::Fault,
    memory::Memory,
    saved_state::{StateError, StateFile},
    warning::Warning,
};

/// The width of an access that is smaller than 32 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Narrow {
    Bits8,
    Bits16,
}

/// One block of registers. Offsets start at its base address.
pub trait Device {
    fn read(&mut self, offset: u32) -> Result<u32, Fault>;

    /// A write can start a copy, so it also receives the memory.
    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault>;

    /// A device that has no such registers returns nothing, and the access is a fault.
    fn read_narrow(&mut self, _offset: u32, _width: Narrow) -> Option<Result<u32, Fault>> {
        None
    }

    /// The bits of the value above the width are 0. A device can refuse it as in `read_narrow`.
    fn write_narrow(
        &mut self,
        _offset: u32,
        _width: Narrow,
        _value: u32,
        _memory: &mut Memory,
    ) -> Option<Result<(), Fault>> {
        None
    }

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

    /// The CPU cycles until time can change the interrupt lines. The number can be too
    /// small, but not too large. `None` tells that only an access can change them.
    /// See docs/design.md#events
    fn cycles_to_event(&self) -> Option<u64> {
        None
    }

    /// Puts the data into the memory that is only in the host, for example in its GPU. The
    /// machine calls it before a save.
    fn write_back(&mut self, _memory: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    /// Saves or loads the state in a section with its own name. A handle to a part of a different
    /// device only calls `StateFile::saved_by`. See docs/design.md#saved-states
    ///
    /// This default is temporary. Write the function for each new device.
    fn state(&mut self, _file: &mut StateFile<'_>) -> Result<(), StateError> {
        Err(StateError::NotWritten(self.name()))
    }

    /// The bus uses it in a message about an error in the device.
    fn name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}

/// The machine keeps one handle, and the bus has the other one.
impl<T: Device> Device for Rc<RefCell<T>> {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.borrow_mut().read(offset)
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        self.borrow_mut().write(offset, value, memory)
    }

    fn read_narrow(&mut self, offset: u32, width: Narrow) -> Option<Result<u32, Fault>> {
        self.borrow_mut().read_narrow(offset, width)
    }

    fn write_narrow(
        &mut self,
        offset: u32,
        width: Narrow,
        value: u32,
        memory: &mut Memory,
    ) -> Option<Result<(), Fault>> {
        self.borrow_mut().write_narrow(offset, width, value, memory)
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

    fn cycles_to_event(&self) -> Option<u64> {
        self.borrow().cycles_to_event()
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.borrow_mut().write_back(memory)
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        self.borrow_mut().state(file)
    }

    fn name(&self) -> &'static str {
        self.borrow().name()
    }
}
