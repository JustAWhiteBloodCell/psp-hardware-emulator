//! The access permissions of the bus. See docs/hardware/memory-protection.md.

use std::ops::Range;

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    processor::Processor,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "memory protection";
const REGISTERS: usize = 0x54 / 4;
/// ARK-4 writes all bits from here to the end, and a console continues.
/// See docs/hardware/memory-protection.md#registers-from-0x1c000040
const PARTLY_KNOWN: Range<u32> = 0x40..0x80;

const STATE: SectionId = SectionId {
    name: DEVICE,
    version: 3,
};
/// An emulator with this version had a fault in the place of each warning.
const OLD_STATE: SectionId = SectionId {
    version: 2,
    ..STATE
};

/// The registers keep their values. We do not examine the accesses of the CPU.
pub struct MemoryProtection {
    processor: Processor,
    registers: [u32; REGISTERS],
    warnings: Warnings,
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
            warnings: Warnings::new(DEVICE),
        }
    }

    fn ignore(&mut self, offset: u32, value: u32) {
        let what =
            format!("ignored the unknown bits of the register at offset {offset:#x} in the value");
        self.warnings.add(what, value);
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
        let known = match self.known_bits(offset) {
            Err(_) if PARTLY_KNOWN.contains(&offset) && offset.is_multiple_of(4) => {
                self.ignore(offset, value);
                return Ok(());
            }
            known => known?,
        };
        let unknown = value & !known;
        if unknown != 0 && PARTLY_KNOWN.contains(&offset) {
            self.ignore(offset, value);
        } else if unknown != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the protection bits",
                value: unknown,
            });
        }
        self.registers[offset as usize / 4] = value & known;
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            // The construction of the machine gives it.
            processor: _,
            registers,
            warnings,
        } = self;
        let without_warnings = file.has_version(OLD_STATE);
        let id = if without_warnings { OLD_STATE } else { STATE };
        file.section(id, |section| {
            section.value(registers)?;
            if without_warnings {
                *warnings = Warnings::new(DEVICE);
                return Ok(());
            }
            section.value(warnings)
        })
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
