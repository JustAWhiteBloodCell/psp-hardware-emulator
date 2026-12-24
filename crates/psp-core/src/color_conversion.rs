//! The part of `DMACplus` that changes video pictures to RGB.
//! See docs/hardware/display.md#color-conversion.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "color conversion";
const CONTROL: u32 = 0x10;

/// Three numbers of 10 bits.
const MATRIX_BITS: u32 = 0x3FFF_FFFF;
const LAST_BITS: u32 = 0x1FF;

/// We do not emulate a conversion, so the registers only keep their values.
#[derive(Default)]
pub struct ColorConversion {
    matrix: [u32; 3],
    last: u32,
}

impl ColorConversion {
    /// The register and its known bits.
    fn register(&mut self, offset: u32) -> Result<(&mut u32, u32), Fault> {
        match offset {
            0x00 => Ok((&mut self.matrix[0], MATRIX_BITS)),
            0x04 => Ok((&mut self.matrix[1], MATRIX_BITS)),
            0x08 => Ok((&mut self.matrix[2], MATRIX_BITS)),
            0x0C => Ok((&mut self.last, LAST_BITS)),
            _ => Err(Fault::Register {
                device: DEVICE,
                offset,
            }),
        }
    }
}

impl Device for ColorConversion {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            CONTROL => Ok(0),
            _ => self.register(offset).map(|(register, _)| *register),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        if offset == CONTROL {
            return match value {
                0 => Ok(()),
                _ => Err(unsupported("a conversion with the control value", value)),
            };
        }
        let (register, bits) = self.register(offset)?;
        if value & !bits != 0 {
            return Err(unsupported("the matrix value", value));
        }
        *register = value;
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self { matrix, last } = self;
        file.section(id, |section| {
            section.value(matrix)?;
            section.value(last)
        })
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
