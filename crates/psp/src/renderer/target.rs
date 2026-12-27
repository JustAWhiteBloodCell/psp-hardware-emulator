//! A color buffer of the PSP on the GPU.

use super::Error;
use gpu::{Image, KeptDownload, KeptUpload, Kind};
use psp_core::{graphics_engine::state::ColorBuffer, memory::Memory};
use sdl3::gpu::Device;
use std::ops::Range;

/// The part of a buffer that a draw can change. It ends after the last pixel of the last line.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub lines: u32,
    /// The pixels of the last line. All other lines are complete.
    pub last_line: u32,
}

pub struct Target {
    image: Image,
    buffer: ColorBuffer,
    part: Part,
}

impl Target {
    /// Reads a part of the buffer from the memory. A line has the width of the stride.
    pub fn read(
        device: &Device,
        kept: &mut KeptUpload,
        buffer: ColorBuffer,
        part: Part,
        memory: &Memory,
    ) -> Result<Self, Error> {
        let image = Image::new(device, Kind::Color, buffer.stride, part.lines)?;
        let format = buffer.format;
        let pixels = memory.slice(buffer.address, size(buffer, part))?;
        let mut rgba: Vec<u8> = pixels
            .chunks_exact(format.size())
            .flat_map(|pixel| format.rgba(pixel))
            .collect();
        // No draw changes the other pixels of the last line, so their color has no effect.
        rgba.resize((buffer.stride * part.lines) as usize * 4, 0);
        image.upload_with(kept, &rgba)?;
        Ok(Self {
            image,
            buffer,
            part,
        })
    }

    pub fn image(&self) -> &Image {
        &self.image
    }

    /// From the first byte to the last one that the target can write.
    pub fn addresses(&self) -> Range<u64> {
        addresses(self.buffer, self.part)
    }

    /// The target has at least this part of the same buffer.
    pub fn contains(&self, buffer: ColorBuffer, part: Part) -> bool {
        self.buffer == buffer && size(buffer, self.part) >= size(buffer, part)
    }

    /// Writes the part back to the memory. A pixel without a change keeps its bits.
    pub fn write(&self, kept: &mut KeptDownload, memory: &mut Memory) -> Result<(), Error> {
        let format = self.buffer.format;
        let rgba = self.image.download_with(kept)?;
        let (colors, _) = rgba.as_chunks();
        let pixels = memory.slice_mut(self.buffer.address, size(self.buffer, self.part))?;
        for (pixel, &color) in pixels.chunks_exact_mut(format.size()).zip(colors) {
            pixel.copy_from_slice(&format.encode(color)[..format.size()]);
        }
        Ok(())
    }
}

/// From the first byte to the last one of this part.
pub fn addresses(buffer: ColorBuffer, part: Part) -> Range<u64> {
    let start = u64::from(buffer.address.0);
    start..start + size(buffer, part) as u64
}

/// The bytes from the start of the buffer to the end of the part.
fn size(buffer: ColorBuffer, part: Part) -> usize {
    let pixels = buffer.stride * (part.lines - 1) + part.last_line;
    pixels as usize * buffer.format.size()
}
