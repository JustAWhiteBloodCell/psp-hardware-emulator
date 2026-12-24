//! The controller of the main memory. See docs/hardware/memory-controller.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "memory controller";
const FLUSH: u32 = 0x04;
const COMMAND: u32 = 0x20;
const PARAMETER: u32 = 0x24;
const REFRESH: u32 = 0x2C;
const SETTINGS_30: u32 = 0x30;
const SETTINGS_34: u32 = 0x34;
const SETTINGS_38: u32 = 0x38;
const CALIBRATION: u32 = 0x40;
const SETTINGS_44: u32 = 0x44;

const FLUSH_BITS: u32 = 0x0F;

const SET_MODE: u32 = 0x8020;
const REFRESH_NOW: u32 = 0x8022;
const PRECHARGE: u32 = 0x8025;

/// The memory operates from the start, so the settings have no effect.
#[derive(Default)]
pub struct MemoryController {
    command: u32,
    parameter: u32,
    refresh: u32,
    calibration: u32,
    settings_30: u32,
    settings_34: u32,
    settings_38: u32,
    settings_44: u32,
}

impl MemoryController {
    fn register(&mut self, offset: u32) -> Result<&mut u32, Fault> {
        match offset {
            COMMAND => Ok(&mut self.command),
            PARAMETER => Ok(&mut self.parameter),
            REFRESH => Ok(&mut self.refresh),
            CALIBRATION => Ok(&mut self.calibration),
            SETTINGS_30 => Ok(&mut self.settings_30),
            SETTINGS_34 => Ok(&mut self.settings_34),
            SETTINGS_38 => Ok(&mut self.settings_38),
            SETTINGS_44 => Ok(&mut self.settings_44),
            _ => Err(Fault::Register {
                device: DEVICE,
                offset,
            }),
        }
    }
}

impl Device for MemoryController {
    /// The busy bits of the flush and the command registers are always 0.
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        if offset == FLUSH {
            return Ok(0);
        }
        self.register(offset).map(|register| *register)
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match (offset, value) {
            (FLUSH, _) if value & !FLUSH_BITS == 0 => return Ok(()),
            (FLUSH, _) => return Err(unsupported("the flush bits", value & !FLUSH_BITS)),
            (COMMAND, SET_MODE | REFRESH_NOW | PRECHARGE) => {}
            (COMMAND, _) => return Err(unsupported("the command", value)),
            (CALIBRATION, 0x18 | 0x1A | 0x20) => {}
            (CALIBRATION, _) => return Err(unsupported("the calibration value", value)),
            _ => {}
        }
        *self.register(offset)? = value;
        Ok(())
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
