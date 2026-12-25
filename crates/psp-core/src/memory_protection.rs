//! The access permissions of the bus. See docs/hardware/memory-protection.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    processor::Processor,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "memory protection";
const REGISTERS: usize = 0x54 / 4;

/// The registers keep their values. We do not examine the accesses of the CPU.
pub struct MemoryProtection {
    processor: Processor,
    registers: [u32; REGISTERS],
}

impl Default for MemoryProtection {
    fn default() -> Self {
        Self::new(Processor::Main)
    }
}

impl MemoryProtection {
    pub fn new(processor: Processor) -> Self {
        Self {
            processor,
            registers: [0; REGISTERS],
        }
    }

    fn known_bits(&self, offset: u32) -> Result<u32, Fault> {
        match (self.processor, offset) {
            // We did not see the main CPU use these registers.
            (Processor::MediaEngine, 0x10..=0x2C) if offset.is_multiple_of(4) => Ok(u32::MAX),
            _ => known_bits(offset),
        }
    }
}

impl Device for MemoryProtection {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.known_bits(offset)?;
        Ok(self.registers[offset as usize / 4])
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let unknown = value & !self.known_bits(offset)?;
        if unknown != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the protection bits",
                value: unknown,
            });
        }
        self.registers[offset as usize / 4] = value;
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 2,
        };
        let Self {
            // The construction of the machine gives it.
            processor: _,
            registers,
        } = self;
        file.section(id, |section| section.value(registers))
    }
}

/// The bits that have a memory region or a device region.
fn known_bits(offset: u32) -> Result<u32, Fault> {
    match offset {
        0x00 | 0x04 | 0x08 | 0x0C => Ok(u32::MAX),
        0x30 => Ok(0x003F_3FFF),
        0x34 => Ok(0xF003_FFFF),
        0x38 => Ok(0x0F3F_0F0F),
        0x3C => Ok(u32::MAX),
        0x40 => Ok(0x0000_03F3),
        // The function is unknown, but the 1.50 kernel changes these bits.
        0x44 => Ok(0x60),
        // The function is unknown, but the 6.61 kernel changes this bit.
        0x48 => Ok(1),
        // The function is unknown. See docs/hardware/usb.md#start-of-the-driver
        0x50 => Ok(0x0002_0000),
        _ => Err(Fault::Register {
            device: DEVICE,
            offset,
        }),
    }
}
