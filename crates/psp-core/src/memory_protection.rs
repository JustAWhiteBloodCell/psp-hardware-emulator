//! The access permissions of the bus. See docs/hardware/memory-protection.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "memory protection";
const REGISTERS: usize = 0x48 / 4;

/// The registers keep their values. We do not examine the accesses of the CPU.
#[derive(Default)]
pub struct MemoryProtection([u32; REGISTERS]);

impl Device for MemoryProtection {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        known_bits(offset)?;
        Ok(self.0[offset as usize / 4])
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let unknown = value & !known_bits(offset)?;
        if unknown != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the protection bits",
                value: unknown,
            });
        }
        self.0[offset as usize / 4] = value;
        Ok(())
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
        _ => Err(Fault::Register {
            device: DEVICE,
            offset,
        }),
    }
}
