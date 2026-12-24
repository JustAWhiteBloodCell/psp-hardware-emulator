//! The part of DMACplus that sends the framebuffer to the LCD. See docs/hardware/display.md.

use crate::{address::PhysAddr, device::Device, fault::Fault, memory::Memory, screen::PixelFormat};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Framebuffer {
    pub address: PhysAddr,
    pub stride: usize,
    pub format: PixelFormat,
}

impl Framebuffer {
    pub fn rgb(&self, _memory: &Memory) -> Result<Vec<u8>, Fault> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
pub struct Scanout;

impl Scanout {
    pub fn framebuffer(&self) -> Option<Framebuffer> {
        None
    }
}

impl Device for Scanout {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
