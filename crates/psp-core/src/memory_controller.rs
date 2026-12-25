//! The controller of the main memory. See docs/hardware/memory-controller.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "memory controller";
const STATUS: u32 = 0x00;
const FLUSH: u32 = 0x04;
const COMMAND: u32 = 0x20;
const PARAMETER: u32 = 0x24;
const REFRESH: u32 = 0x2C;
const SETTINGS_30: u32 = 0x30;
const SETTINGS_34: u32 = 0x34;
const SETTINGS_38: u32 = 0x38;
const CALIBRATION: u32 = 0x40;
const SETTINGS_44: u32 = 0x44;

const BEFORE_SLEEP: u32 = 0x8002;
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
    /// The busy bits of the status, the flush and the command registers are always 0.
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        if matches!(offset, STATUS | FLUSH) {
            return Ok(0);
        }
        self.register(offset).map(|register| *register)
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match (offset, value) {
            // The driver writes a random value. See docs/hardware/memory-controller.md
            (FLUSH, _) => return Ok(()),
            (COMMAND, BEFORE_SLEEP | SET_MODE | REFRESH_NOW | PRECHARGE) => {}
            (COMMAND, _) => return Err(unsupported("the command", value)),
            (CALIBRATION, 0x18 | 0x1A | 0x20 | 0x2A | 0x2B) => {}
            (CALIBRATION, _) => return Err(unsupported("the calibration value", value)),
            _ => {}
        }
        *self.register(offset)? = value;
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            command,
            parameter,
            refresh,
            calibration,
            settings_30,
            settings_34,
            settings_38,
            settings_44,
        } = self;
        file.section(id, |section| {
            section.value(command)?;
            section.value(parameter)?;
            section.value(refresh)?;
            section.value(calibration)?;
            section.value(settings_30)?;
            section.value(settings_34)?;
            section.value(settings_38)?;
            section.value(settings_44)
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
