//! The timing of the LCD. See docs/hardware/display.md.

use crate::{device::Device, fault::Fault, memory::Memory};

/// The registers that a program can read and write.
const REGISTERS: [std::ops::RangeInclusive<u32>; 3] = [0x00..=0x08, 0x10..=0x2C, 0x40..=0x50];

/// Keeps the values, but the picture always has the size of the LCD.
#[derive(Default)]
pub struct LcdController {
    registers: [u32; 0x54 / 4],
}

impl LcdController {
    fn register(&mut self, offset: u32) -> Result<&mut u32, Fault> {
        if REGISTERS.iter().any(|range| range.contains(&offset)) {
            Ok(&mut self.registers[offset as usize / 4])
        } else {
            Err(Fault::Register {
                device: "LCD controller",
                offset,
            })
        }
    }
}

impl Device for LcdController {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.register(offset).copied()
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        *self.register(offset)? = value;
        Ok(())
    }
}
