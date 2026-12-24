//! The start registers of the graphics memory. See docs/hardware/graphics-memory.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "graphics memory control";
const RESET: u32 = 0x10;
const ENABLE: u32 = 0x40;

/// The memory always operates, so this device has no state.
#[derive(Default)]
pub struct GraphicsMemory;

impl Device for GraphicsMemory {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            RESET => Ok(0),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match (offset, value) {
            (RESET, _) | (ENABLE, 1) => Ok(()),
            (ENABLE, _) => Err(Fault::Unsupported {
                device: DEVICE,
                what: "the enable value",
                value,
            }),
            _ => Err(unknown_register(offset)),
        }
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
