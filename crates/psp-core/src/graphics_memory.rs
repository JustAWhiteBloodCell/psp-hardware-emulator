//! The start registers of the graphics memory. See docs/hardware/graphics-memory.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "graphics memory control";
const RESET: u32 = 0x10;
const REFRESH: u32 = 0x20;
const ENABLE: u32 = 0x40;
const TRANSLATION_OFF: u32 = 0x70;
const UNKNOWN_90: u32 = 0x90;

/// The memory always operates. These registers only keep their value.
#[derive(Default)]
pub struct GraphicsMemory {
    refresh: Option<u32>,
    translation_off: Option<u32>,
}

impl Device for GraphicsMemory {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        let value = match offset {
            RESET => Some(0),
            REFRESH => self.refresh,
            TRANSLATION_OFF => self.translation_off,
            _ => None,
        };
        value.ok_or(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match (offset, value) {
            (RESET, _) | (ENABLE, 1) | (UNKNOWN_90, 3) => {}
            (REFRESH, 0x6C4) => self.refresh = Some(value),
            (TRANSLATION_OFF, 1) => self.translation_off = Some(value),
            _ => return Err(refuse(offset, value)),
        }
        Ok(())
    }
}

fn refuse(offset: u32, value: u32) -> Fault {
    let what = match offset {
        ENABLE => "the enable value",
        REFRESH => "the refresh value",
        TRANSLATION_OFF => "the address translation value",
        UNKNOWN_90 => "the value of register 0x90",
        _ => return unknown_register(offset),
    };
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
