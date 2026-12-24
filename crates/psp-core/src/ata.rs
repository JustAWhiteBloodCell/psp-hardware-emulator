//! The ATA controller of the UMD drive. See docs/hardware/umd.md#ata-controller.

use crate::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
};

const DEVICE: &str = "ATA controller";
const IDENTITY: u32 = 0x00;
const IDENTITY_VALUE: u32 = 0x0001_0033;
/// The registers 2 to 6 of an ATAPI drive after a reset. The last one selects drive 0.
const SIGNATURE: [u32; 5] = [0x01, 0x01, 0x14, 0xEB, 0x00];
const STATUS: u32 = 0x07;
const ALTERNATE_STATUS: u32 = 0x0E;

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
        if offset == IDENTITY {
            return Ok(IDENTITY_VALUE);
        }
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

    fn read_narrow(&mut self, offset: u32, width: Narrow) -> Option<Result<u32, Fault>> {
        (width == Narrow::Bits8).then(|| match offset {
            2..=6 => Ok(SIGNATURE[offset as usize - 2]),
            STATUS | ALTERNATE_STATUS => Ok(0),
            _ => Err(unknown_drive_register(offset)),
        })
    }

    fn write_narrow(
        &mut self,
        offset: u32,
        width: Narrow,
        _: u32,
        _: &mut Memory,
    ) -> Option<Result<(), Fault>> {
        (width == Narrow::Bits8).then_some(Err(unknown_drive_register(offset)))
    }
}

fn unknown_drive_register(offset: u32) -> Fault {
    Fault::Register {
        device: "ATA drive",
        offset,
    }
}
