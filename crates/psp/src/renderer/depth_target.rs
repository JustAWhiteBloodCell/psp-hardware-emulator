//! A depth buffer of the PSP on the GPU.

use super::{Error, switches::unsupported, target::Part};
use gpu::{Image, KeptDownload, KeptUpload, Kind};
use psp_core::{address::PhysAddr, graphics_engine::state::DepthBuffer, memory::Memory};
use sdl3::gpu::Device;
use std::ops::Range;

const DEPTH_SIZE: u32 = 2;

/// The image has the size of the color image, so its lines can be longer than the used part.
pub struct DepthTarget {
    image: Image,
    buffer: DepthBuffer,
    width: u32,
    lines: u32,
}

impl DepthTarget {
    /// Reads the lines from their start to the end of the drawing area.
    pub fn read(
        device: &Device,
        kept: &mut KeptUpload,
        buffer: DepthBuffer,
        part: Part,
        (image_width, height): (u32, u32),
        memory: &Memory,
    ) -> Result<Self, Error> {
        let (width, lines) = (part.last_line, part.lines);
        // The stride has no effect on the first line.
        if lines > 1 && width > buffer.stride {
            let what = "a drawing area that is wider than the stride of the depth buffer";
            return Err(unsupported(what, buffer.stride).into());
        }
        let target = Self {
            image: Image::new(device, Kind::Depth, image_width, height)?,
            buffer,
            width,
            lines,
        };
        // No draw uses the other depths, so their value has no effect.
        let mut depths = vec![0; (image_width * height * DEPTH_SIZE) as usize];
        for (line, y) in depths.chunks_exact_mut(target.image_line()).zip(0..lines) {
            let bytes = memory.slice(target.line(y), target.line_size())?;
            line[..bytes.len()].copy_from_slice(bytes);
        }
        target.image.upload_with(kept, &depths)?;
        Ok(target)
    }

    pub fn image(&self) -> &Image {
        &self.image
    }

    /// The width and the height of the image.
    pub fn size(&self) -> (u32, u32) {
        let image = self.image.texture();
        (image.width(), image.height())
    }

    /// From the first byte to the last one that the target can write. The bytes between two lines are
    /// in this area, but the target does not have them.
    pub fn addresses(&self) -> Range<u64> {
        area(self.buffer, self.width, self.lines)
    }

    /// The target has at least this part of the same buffer.
    pub fn contains(&self, buffer: DepthBuffer, part: Part) -> bool {
        self.buffer == buffer && self.width >= part.last_line && self.lines >= part.lines
    }

    pub fn write(&self, kept: &mut KeptDownload, memory: &mut Memory) -> Result<(), Error> {
        let depths = self.image.download_with(kept)?;
        for (line, y) in depths.chunks_exact(self.image_line()).zip(0..self.lines) {
            let bytes = memory.slice_mut(self.line(y), self.line_size())?;
            bytes.copy_from_slice(&line[..self.line_size()]);
        }
        Ok(())
    }

    fn line(&self, y: u32) -> PhysAddr {
        PhysAddr(self.buffer.address.0 + y * self.buffer.stride * DEPTH_SIZE)
    }

    fn line_size(&self) -> usize {
        (self.width * DEPTH_SIZE) as usize
    }

    fn image_line(&self) -> usize {
        (self.image.texture().width() * DEPTH_SIZE) as usize
    }
}

/// From the first byte to the last one of this part.
pub fn addresses(buffer: DepthBuffer, part: Part) -> Range<u64> {
    area(buffer, part.last_line, part.lines)
}

fn area(buffer: DepthBuffer, width: u32, lines: u32) -> Range<u64> {
    let start = u64::from(buffer.address.0);
    let pixels = (lines - 1) * buffer.stride + width;
    start..start + u64::from(pixels * DEPTH_SIZE)
}
