//! The ATA controller of the UMD drive. See docs/hardware/umd.md#ata-controller.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "ATA controller";
const IDENTITY: u32 = 0x00;
const IDENTITY_VALUE: u32 = 0x0001_0033;
const OPERATE: u32 = 0x10;

/// The registers that the driver writes, and the value of each one.
const KNOWN: [(u32, u32); 8] = [
    (0x04, 0x0402_8002),
    (OPERATE, 1),
    (0x14, 0x0105_0A01),
    (0x1C, 0x0002_0A0C),
    (0x34, 0),
    (0x38, 0x0001_0100),
    (0x40, 1),
    (0x44, 0xFECC_0000),
];

/// The registers only keep their values.
#[derive(Default)]
pub struct Ata([u32; KNOWN.len()]);

impl Device for Ata {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        if offset == IDENTITY {
            return Ok(IDENTITY_VALUE);
        }
        find(offset).map(|(index, _)| self.0[index])
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let (index, known) = find(offset)?;
        let is_stop = (offset, value) == (OPERATE, 0);
        if value != known && !is_stop {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the register value",
                value,
            });
        }
        self.0[index] = value;
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self(registers) = self;
        file.section(id, |section| section.value(registers))
    }
}

/// The index of a register and its known value.
fn find(offset: u32) -> Result<(usize, u32), Fault> {
    KNOWN
        .iter()
        .enumerate()
        .find(|(_, (register, _))| *register == offset)
        .map(|(index, (_, value))| (index, *value))
        .ok_or(Fault::Register {
            device: DEVICE,
            offset,
        })
}
