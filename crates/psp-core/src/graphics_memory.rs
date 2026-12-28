//! The start registers of the graphics memory. See docs/hardware/graphics-memory.md.

mod width;

pub use width::Width;

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "graphics memory control";
const STATE: SectionId = SectionId {
    name: DEVICE,
    version: 3,
};
/// The address translation was always off in this version.
const OLD_STATE: SectionId = SectionId {
    version: 2,
    ..STATE
};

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

const NO_TRANSLATION: &str = "the address translation has no effect, \
    so data from 0x04200000 can be in the wrong sequence, the width is";

/// The memory always operates. These registers only keep their value.
pub struct GraphicsMemory {
    refresh_mode: u32,
    refresh: Option<u32>,
    refresh_30: Option<u32>,
    enable: Option<u32>,
    is_translation_on: bool,
    translation_width: u32,
    warnings: Warnings,
}

impl Default for GraphicsMemory {
    fn default() -> Self {
        Self {
            refresh_mode: 0,
            refresh: None,
            refresh_30: None,
            enable: None,
            is_translation_on: false,
            translation_width: 0,
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl GraphicsMemory {
    fn warn_about_translation(&mut self) {
        if self.is_translation_on {
            self.warnings.add(NO_TRANSLATION, self.translation_width);
        }
    }
}

impl Device for GraphicsMemory {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        let value = match offset {
            REFRESH_MODE => Some(self.refresh_mode),
            RESET => Some(0),
            REFRESH => self.refresh,
            REFRESH_30 => self.refresh_30,
            ENABLE => self.enable,
            TRANSLATION_OFF => Some(u32::from(!self.is_translation_on)),
            TRANSLATION_WIDTH => Some(self.translation_width),
            _ => None,
        };
        value.ok_or(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match (offset, value) {
            (RESET, _) | (UNKNOWN_90, 3) => {}
            (REFRESH_MODE, _) if value & !REFRESH_MODE_BITS == 0 => self.refresh_mode = value,
            (REFRESH, _) if value & !REFRESH_BITS == 0 => self.refresh = Some(value),
            (REFRESH_30, _) if value & !REFRESH_30_BITS == 0 => self.refresh_30 = Some(value),
            (ENABLE, 1 | 3) => self.enable = Some(value),
            (TRANSLATION_OFF, 0 | 1) => {
                self.is_translation_on = value == 0;
                self.warn_about_translation();
            }
            (TRANSLATION_WIDTH, 0 | 0x100 | 0x200 | 0x400 | 0x800) => {
                self.translation_width = value;
                self.warn_about_translation();
            }
            _ => return Err(refuse(offset, value)),
        }
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            refresh_mode,
            refresh,
            refresh_30,
            enable,
            is_translation_on,
            translation_width,
            warnings,
        } = self;
        let without_translation = file.has_version(OLD_STATE);
        let id = if without_translation {
            OLD_STATE
        } else {
            STATE
        };
        file.section(id, |section| {
            section.value(refresh_mode)?;
            section.value(refresh)?;
            section.value(refresh_30)?;
            section.value(enable)?;
            if without_translation {
                *is_translation_on = false;
                *translation_width = 0;
                *warnings = Warnings::new(DEVICE);
                return Ok(());
            }
            section.value(is_translation_on)?;
            section.value(translation_width)?;
            section.value(warnings)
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
