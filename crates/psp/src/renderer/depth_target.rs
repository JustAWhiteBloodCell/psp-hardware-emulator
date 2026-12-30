//! A depth buffer of the PSP on the GPU.

use super::{Error, switches::unsupported, target::Part};
use gpu::{Image, KeptDownload, KeptUpload, Kind};
use psp_core::{
    address::PhysAddr, fault::Fault, graphics_engine::state::DepthBuffer, memory::Memory,
};
use sdl3::gpu::Device;
use std::ops::Range;

const DEPTH_SIZE: u32 = 2;

/// The place of the depths in the memory. It does not use the GPU.
#[derive(Clone, Copy, Debug)]
pub struct DepthPlace {
    pub buffer: DepthBuffer,
    pub part: Part,
    /// The image has the size of the color image, so its lines can be longer than the used part.
    pub image_size: (u32, u32),
}

pub struct DepthTarget {
    image: Image,
    place: DepthPlace,
}

impl DepthPlace {
    /// Reads the lines from their start to the end of the drawing area, without the bytes between
    /// two lines.
    pub fn read(self, memory: &Memory) -> Result<Vec<u8>, Fault> {
        // The stride has no effect on the first line.
        if self.part.lines > 1 && self.part.last_line > self.buffer.stride {
            let what = "a drawing area that is wider than the stride of the depth buffer";
            return Err(unsupported(what, self.buffer.stride));
        }
        let mut depths = Vec::with_capacity(self.line_size() * self.part.lines as usize);
        for y in 0..self.part.lines {
            depths.extend_from_slice(memory.slice(self.line(y), self.line_size())?);
        }
        Ok(depths)
    }

    /// The bytes are from `DepthTarget::depths`.
    pub fn write(self, depths: &[u8], memory: &mut Memory) -> Result<(), Fault> {
        for (line, y) in depths.chunks_exact(self.line_size()).zip(0..) {
            let bytes = memory.slice_mut(self.line(y), line.len())?;
            bytes.copy_from_slice(line);
        }
        Ok(())
    }

    /// From the first byte to the last one that the target can write. The bytes between two lines are
    /// in this area, but the target does not have them.
    pub fn addresses(self) -> Range<u64> {
        let start = u64::from(self.buffer.address.0);
        let pixels = (self.part.lines - 1) * self.buffer.stride + self.part.last_line;
        start..start + u64::from(pixels * DEPTH_SIZE)
    }

    /// The place has at least this part of the same buffer, and an image of the same size.
    pub fn contains(self, other: Self) -> bool {
        self.buffer == other.buffer
            && self.image_size == other.image_size
            && self.part.last_line >= other.part.last_line
            && self.part.lines >= other.part.lines
    }

    fn line(self, y: u32) -> PhysAddr {
        PhysAddr(self.buffer.address.0 + y * self.buffer.stride * DEPTH_SIZE)
    }

    fn line_size(self) -> usize {
        (self.part.last_line * DEPTH_SIZE) as usize
    }

    fn image_line(self) -> usize {
        (self.image_size.0 * DEPTH_SIZE) as usize
    }
}

impl DepthTarget {
    /// The bytes are from `DepthPlace::read`.
    pub fn new(
        device: &Device,
        kept: &mut KeptUpload,
        place: DepthPlace,
        depths: &[u8],
    ) -> Result<Self, Error> {
        let (width, height) = place.image_size;
        let image = Image::new(device, Kind::Depth, width, height)?;
        // No draw uses the other depths, so their value has no effect.
        let mut all = vec![0; place.image_line() * height as usize];
        let lines = depths.chunks_exact(place.line_size());
        for (line, depths) in all.chunks_exact_mut(place.image_line()).zip(lines) {
            line[..depths.len()].copy_from_slice(depths);
        }
        image.upload_with(kept, &all)?;
        Ok(Self { image, place })
    }

    pub fn image(&self) -> &Image {
        &self.image
    }

    /// The bytes for the memory.
    pub fn depths(&self, kept: &mut KeptDownload) -> Result<Vec<u8>, Error> {
        let all = self.image.download_with(kept)?;
        let lines = all.chunks_exact(self.place.image_line());
        let lines = lines.take(self.place.part.lines as usize);
        Ok(lines
            .flat_map(|line| &line[..self.place.line_size()])
            .copied()
            .collect())
    }
}
