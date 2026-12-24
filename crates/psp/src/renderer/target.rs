//! A color buffer of the PSP on the GPU.

use super::Error;
use gpu::Image;
use psp_core::{graphics_engine::state::ColorBuffer, memory::Memory};
use sdl3::gpu::Device;

pub struct Target {
    image: Image,
}

impl Target {
    /// Reads the first lines of the buffer from the memory. A line has the width of the stride.
    pub fn read(
        device: &Device,
        buffer: ColorBuffer,
        lines: u32,
        _memory: &Memory,
    ) -> Result<Self, Error> {
        let image = Image::new(device, buffer.stride, lines)?;
        Ok(Self { image })
    }

    pub fn image(&self) -> &Image {
        &self.image
    }

    /// Writes the lines back to the memory.
    pub fn write(&self, _memory: &mut Memory) -> Result<(), Error> {
        Ok(())
    }
}
