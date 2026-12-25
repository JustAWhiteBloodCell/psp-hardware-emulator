//! The start registers of the graphics memory. See docs/hardware/graphics-memory.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "graphics memory control";
const REFRESH_MODE: u32 = 0x00;
const RESET: u32 = 0x10;
const REFRESH: u32 = 0x20;
const REFRESH_30: u32 = 0x30;
const ENABLE: u32 = 0x40;
const TRANSLATION_OFF: u32 = 0x70;
const TRANSLATION_WIDTH: u32 = 0x80;
const UNKNOWN_90: u32 = 0x90;

const REFRESH_MODE_BITS: u32 = 0x00F0_0000;
const REFRESH_BITS: u32 = 0x003F_FFFF;
const REFRESH_30_BITS: u32 = 0x3FF;

/// The memory always operates, and its address translation is always off.
/// These registers only keep their value.
#[derive(Default)]
pub struct GraphicsMemory {
    refresh_mode: u32,
    refresh: Option<u32>,
    refresh_30: Option<u32>,
    enable: Option<u32>,
}

impl Device for GraphicsMemory {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        let value = match offset {
            REFRESH_MODE => Some(self.refresh_mode),
            RESET => Some(0),
            REFRESH => self.refresh,
            REFRESH_30 => self.refresh_30,
            ENABLE => self.enable,
            TRANSLATION_OFF => Some(1),
            TRANSLATION_WIDTH => Some(0),
            _ => None,
        };
        value.ok_or(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match (offset, value) {
            (RESET, _) | (TRANSLATION_OFF, 1) | (TRANSLATION_WIDTH, 0) | (UNKNOWN_90, 3) => {}
            (REFRESH_MODE, _) if value & !REFRESH_MODE_BITS == 0 => self.refresh_mode = value,
            (REFRESH, _) if value & !REFRESH_BITS == 0 => self.refresh = Some(value),
            (REFRESH_30, _) if value & !REFRESH_30_BITS == 0 => self.refresh_30 = Some(value),
            (ENABLE, 1 | 3) => self.enable = Some(value),
            _ => return Err(refuse(offset, value)),
        }
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 2,
        };
        let Self {
            refresh_mode,
            refresh,
            refresh_30,
            enable,
        } = self;
        file.section(id, |section| {
            section.value(refresh_mode)?;
            section.value(refresh)?;
            section.value(refresh_30)?;
            section.value(enable)
        })
    }
}

fn refuse(offset: u32, value: u32) -> Fault {
    let what = match offset {
        REFRESH_MODE => "the refresh mode",
        ENABLE => "the enable value",
        REFRESH => "the refresh value",
        REFRESH_30 => "the value of register 0x30",
        TRANSLATION_OFF => "the address translation value",
        TRANSLATION_WIDTH => "the address translation width",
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
