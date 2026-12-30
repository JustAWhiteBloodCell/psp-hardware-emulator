//! A color buffer of the PSP on the GPU.

use super::Error;
use gpu::{Image, KeptDownload, KeptUpload, Kind};
use psp_core::{fault::Fault, graphics_engine::state::ColorBuffer, memory::Memory};
use sdl3::gpu::Device;
use std::ops::Range;

/// The part of a buffer that a draw can change. It ends after the last pixel of the last line.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub lines: u32,
    /// The pixels of the last line. All other lines are complete.
    pub last_line: u32,
}

/// The place of the pixels in the memory. It does not use the GPU.
#[derive(Clone, Copy, Debug)]
pub struct ColorPlace {
    pub buffer: ColorBuffer,
    pub part: Part,
}

pub struct Target {
    image: Image,
    place: ColorPlace,
}

impl ColorPlace {
    pub fn read(self, memory: &Memory) -> Result<Vec<u8>, Fault> {
        Ok(memory.slice(self.buffer.address, self.size())?.to_vec())
    }

    /// The bytes are from `Target::pixels`.
    pub fn write(self, pixels: &[u8], memory: &mut Memory) -> Result<(), Fault> {
        let bytes = memory.slice_mut(self.buffer.address, self.size())?;
        bytes.copy_from_slice(pixels);
        Ok(())
    }

    /// From the first byte to the last one that the target can write.
    pub fn addresses(self) -> Range<u64> {
        let start = u64::from(self.buffer.address.0);
        start..start + self.size() as u64
    }

    /// The place has at least this part of the same buffer.
    pub fn contains(self, other: Self) -> bool {
        self.buffer == other.buffer && self.size() >= other.size()
    }

    /// A line of the image has the width of the stride.
    pub fn image_size(self) -> (u32, u32) {
        (self.buffer.stride, self.part.lines)
    }

    /// The bytes from the start of the buffer to the end of the part.
    fn size(self) -> usize {
        let pixels = self.buffer.stride * (self.part.lines - 1) + self.part.last_line;
        pixels as usize * self.buffer.format.size()
    }
}

impl Target {
    /// The bytes are from `ColorPlace::read`.
    pub fn new(
        device: &Device,
        kept: &mut KeptUpload,
        place: ColorPlace,
        pixels: &[u8],
    ) -> Result<Self, Error> {
        let (width, height) = place.image_size();
        let image = Image::new(device, Kind::Color, width, height)?;
        let format = place.buffer.format;
        let mut rgba: Vec<u8> = pixels
            .chunks_exact(format.size())
            .flat_map(|pixel| format.rgba(pixel))
            .collect();
        // No draw changes the other pixels of the last line, so their color has no effect.
        rgba.resize((width * height) as usize * 4, 0);
        image.upload_with(kept, &rgba)?;
        Ok(Self { image, place })
    }

    pub fn image(&self) -> &Image {
        &self.image
    }

    /// The bytes for the memory. A pixel without a change keeps its bits.
    pub fn pixels(&self, kept: &mut KeptDownload) -> Result<Vec<u8>, Error> {
        let format = self.place.buffer.format;
        let rgba = self.image.download_with(kept)?;
        let (colors, _) = rgba.as_chunks();
        let mut pixels = vec![0; self.place.size()];
        for (pixel, &color) in pixels.chunks_exact_mut(format.size()).zip(colors) {
            pixel.copy_from_slice(&format.encode(color)[..format.size()]);
        }
        Ok(pixels)
    }
}
