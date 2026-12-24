//! A color buffer of the PSP on the GPU.

use super::Error;
use gpu::Image;
use psp_core::{graphics_engine::state::ColorBuffer, memory::Memory, screen::PixelFormat};
use sdl3::gpu::Device;

pub struct Target {
    image: Image,
    buffer: ColorBuffer,
}

impl Target {
    /// Reads the first lines of the buffer from the memory. A line has the width of the stride.
    pub fn read(
        device: &Device,
        buffer: ColorBuffer,
        lines: u32,
        memory: &Memory,
    ) -> Result<Self, Error> {
        let image = Image::new(device, buffer.stride, lines)?;
        let format = buffer.format;
        let pixels = memory.slice(buffer.address, size(&image, format))?;
        let rgba: Vec<u8> = pixels
            .chunks_exact(format.size())
            .flat_map(|pixel| format.rgba(pixel))
            .collect();
        image.upload(&rgba)?;
        Ok(Self { image, buffer })
    }

    pub fn image(&self) -> &Image {
        &self.image
    }

    pub fn buffer(&self) -> ColorBuffer {
        self.buffer
    }

    pub fn lines(&self) -> u32 {
        self.image.texture().height()
    }

    /// Writes the lines back to the memory. A pixel without a change keeps its bits.
    pub fn write(&self, memory: &mut Memory) -> Result<(), Error> {
        let format = self.buffer.format;
        let rgba = self.image.download()?;
        let (colors, _) = rgba.as_chunks();
        let pixels = memory.slice_mut(self.buffer.address, size(&self.image, format))?;
        for (pixel, &color) in pixels.chunks_exact_mut(format.size()).zip(colors) {
            pixel.copy_from_slice(&format.encode(color)[..format.size()]);
        }
        Ok(())
    }
}

/// The bytes of the image in the memory of the PSP.
fn size(image: &Image, format: PixelFormat) -> usize {
    let texture = image.texture();
    (texture.width() * texture.height()) as usize * format.size()
}
