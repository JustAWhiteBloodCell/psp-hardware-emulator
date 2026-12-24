//! The ATA controller of the UMD drive. See docs/hardware/umd.md#ata-controller.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "ATA controller";

/// The registers that the driver writes at the start, and the only value of each one.
const START: [(u32, u32); 6] = [
    (0x04, 0x0402_8002),
    (0x10, 1),
    (0x14, 0x0105_0A01),
    (0x1C, 0x0002_0A0C),
    (0x34, 0),
    (0x44, 0xFECC_0000),
];

/// The registers only keep their values.
#[derive(Default)]
pub struct Ata([u32; START.len()]);

impl Device for Ata {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        find(offset).map(|(index, _)| self.0[index])
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let (index, known) = find(offset)?;
        if value != known {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the register value",
                value,
            });
        }
        self.0[index] = value;
        Ok(())
    }
}

/// The index of a register and its known value.
fn find(offset: u32) -> Result<(usize, u32), Fault> {
    START
        .iter()
        .enumerate()
        .find(|(_, (register, _))| *register == offset)
        .map(|(index, (_, value))| (index, *value))
        .ok_or(Fault::Register {
            device: DEVICE,
            offset,
        })
}

/// The registers of the drive itself. They have 8 bits.
pub struct AtaDrive;

impl Device for AtaDrive {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_drive_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_drive_register(offset))
    }
}

fn unknown_drive_register(offset: u32) -> Fault {
    Fault::Register {
        device: "ATA drive",
        offset,
    }
}
