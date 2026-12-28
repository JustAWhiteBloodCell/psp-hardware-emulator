//! The part of `DMACplus` that sends the framebuffer to the LCD. See docs/hardware/display.md.

use crate::{
    address::PhysAddr,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    screen::{HEIGHT, PixelFormat, WIDTH, to_rgb},
};
use std::ops::Range;

const DEVICE: &str = "scanout";
const ADDRESS: u32 = 0x00;
const FORMAT: u32 = 0x04;
const LINE_WIDTH: u32 = 0x08;
const STRIDE: u32 = 0x0C;
const CONFIG: u32 = 0x10;

const CONFIG_ON: u32 = 1 << 0;
const CONFIG_UNKNOWN: u32 = 1 << 1;

/// The location of the picture in memory. The stride is in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Framebuffer {
    pub address: PhysAddr,
    pub stride: usize,
    pub format: PixelFormat,
}

impl Framebuffer {
    /// From the first byte of the picture to the last one.
    pub fn addresses(&self) -> Range<u64> {
        let start = u64::from(self.address.0);
        start..start + self.size() as u64
    }

    fn size(&self) -> usize {
        (self.stride * (HEIGHT - 1) + WIDTH) * self.format.size()
    }

    /// Read the picture as RGB bytes.
    #[expect(
        clippy::expect_used,
        reason = "the slice has the size that to_rgb needs"
    )]
    pub fn rgb(&self, memory: &Memory) -> Result<Vec<u8>, Fault> {
        let bytes = memory.slice(self.address, self.size())?;
        Ok(to_rgb(bytes, self.stride, self.format).expect("the slice has all pixels"))
    }
}

#[derive(Default)]
pub struct Scanout {
    address: u32,
    format: u32,
    width: u32,
    stride: u32,
    config: u32,
}

impl Scanout {
    /// Returns `None` when the scanout is off.
    pub fn framebuffer(&self) -> Option<Framebuffer> {
        (self.config & CONFIG_ON != 0).then_some(Framebuffer {
            address: PhysAddr(self.address),
            stride: self.stride as usize,
            format: pixel_format(self.format)?,
        })
    }
}

impl Device for Scanout {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            ADDRESS => Ok(self.address),
            FORMAT => Ok(self.format),
            LINE_WIDTH => Ok(self.width),
            STRIDE => Ok(self.stride),
            CONFIG => Ok(self.config),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            ADDRESS => self.address = value,
            FORMAT if pixel_format(value).is_some() => self.format = value,
            FORMAT => return Err(unsupported("the pixel format", value)),
            LINE_WIDTH if value == WIDTH as u32 => self.width = value,
            LINE_WIDTH => return Err(unsupported("the width", value)),
            STRIDE => self.stride = value,
            CONFIG if value & !(CONFIG_ON | CONFIG_UNKNOWN) == 0 => self.config = value,
            CONFIG => return Err(unsupported("the configuration", value)),
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            address,
            format,
            width,
            stride,
            config,
        } = self;
        file.section(id, |section| {
            section.value(address)?;
            section.value(format)?;
            section.check(pixel_format(*format).is_some(), "the pixel format")?;
            section.value(width)?;
            section.value(stride)?;
            section.value(config)
        })
    }
}

fn pixel_format(value: u32) -> Option<PixelFormat> {
    match value {
        0 => Some(PixelFormat::Rgba8888),
        1 => Some(PixelFormat::Rgb565),
        2 => Some(PixelFormat::Rgba5551),
        3 => Some(PixelFormat::Rgba4444),
        _ => None,
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
