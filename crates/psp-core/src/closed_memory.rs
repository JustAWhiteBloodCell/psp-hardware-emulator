//! The graphics memory while a different part has newer data. See
//! docs/design.md#closed-graphics-memory

use crate::{fault::Fault, memory::Memory};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

/// A part that has newer data for the graphics memory, and for no other region.
pub trait NewerData {
    /// Writes the data. The memory has only the graphics memory.
    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault>;
}

/// The bytes are not in the memory, so no access can find old ones.
pub struct Closed {
    old: Cell<Vec<u8>>,
    /// Exists after the first access. An access without a change of the memory cannot put the
    /// bytes back into it.
    new: OnceCell<Result<Vec<u8>, Fault>>,
    part: Rc<RefCell<dyn NewerData>>,
}

impl Closed {
    pub fn new(old: Vec<u8>, part: Rc<RefCell<dyn NewerData>>) -> Self {
        Self {
            old: Cell::new(old),
            new: OnceCell::new(),
            part,
        }
    }

    /// The bytes with the newer data.
    pub fn bytes(&self) -> Result<&[u8], Fault> {
        let new = self.new.get_or_init(|| {
            let mut memory = Memory::graphics_memory(self.old.take());
            self.part.borrow_mut().write_back(&mut memory)?;
            Ok(memory.into_graphics_memory())
        });
        new.as_deref().map_err(|&fault| fault)
    }

    /// The newest bytes that the memory can have without a write-back.
    pub fn uncover(self) -> Result<Vec<u8>, Fault> {
        match self.new.into_inner() {
            Some(new) => new,
            None => Ok(self.old.into_inner()),
        }
    }

    /// Tells if an access opened the memory.
    pub fn is_open(&self) -> bool {
        self.new.get().is_some()
    }
}
