//! The Memory Stick controller with no stick. See docs/hardware/memory-stick.md.

use crate::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
};

const DEVICE: &str = "Memory Stick controller";

/// A register of 16 bits. A write of its reset bit makes it 0.
struct Register {
    offset: u32,
    reset: u32,
    /// The other bits that the driver sets at the start.
    known: u32,
    value: u32,
}

pub struct MemoryStick([Register; 2]);

impl Default for MemoryStick {
    fn default() -> Self {
        Self([
            Register {
                offset: 0x04,
                reset: 0x0001,
                known: 0x025C,
                value: 0,
            },
            Register {
                offset: 0x3C,
                reset: 0x8000,
                known: 0x2007,
                value: 0,
            },
        ])
    }
}

impl MemoryStick {
    fn find(&mut self, offset: u32) -> Result<&mut Register, Fault> {
        self.0
            .iter_mut()
            .find(|register| register.offset == offset)
            .ok_or(unknown_register(offset))
    }
}

impl Register {
    fn write(&mut self, value: u32) -> Result<(), Fault> {
        let unknown = value & !(self.reset | self.known);
        if unknown != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the register bits",
                value: unknown,
            });
        }
        self.value = if value & self.reset == 0 { value } else { 0 };
        Ok(())
    }
}

/// All registers have 16 bits.
impl Device for MemoryStick {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_register(offset))
    }

    fn read_narrow(&mut self, offset: u32, width: Narrow) -> Option<Result<u32, Fault>> {
        (width == Narrow::Bits16).then(|| self.find(offset).map(|register| register.value))
    }

    fn write_narrow(
        &mut self,
        offset: u32,
        width: Narrow,
        value: u32,
        _: &mut Memory,
    ) -> Option<Result<(), Fault>> {
        (width == Narrow::Bits16)
            .then(|| self.find(offset).and_then(|register| register.write(value)))
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
