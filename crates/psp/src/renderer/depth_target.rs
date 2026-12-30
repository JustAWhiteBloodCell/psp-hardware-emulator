//! A depth buffer of the PSP on the GPU.

use super::{
    Error,
    switches::{self, unsupported},
    target::Part,
};
use gpu::{Image, KeptDownload, KeptUpload, Kind};
use psp_core::{
    address::PhysAddr,
    closed_memory::have_common_byte,
    fault::Fault,
    graphics_engine::state::{Area, DepthBuffer, State},
    memory::Memory,
};
use sdl3::gpu::Device;
use std::ops::Range;

const DEPTH_SIZE: u32 = 2;

/// The depths that a draw needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Depths {
    pub buffer: DepthBuffer,
    /// The first pixel of each line. It is 0 if the lines are not too short.
    pub first: u32,
}

/// The place of the depths in the memory. It does not use the GPU.
#[derive(Clone, Copy, Debug)]
pub struct DepthPlace {
    pub depths: Depths,
    pub part: Part,
    /// The image has the size of the color image, so its lines can be longer than the used part.
    pub image_size: (u32, u32),
}

pub struct DepthTarget {
    image: Image,
    place: DepthPlace,
}

impl DepthPlace {
    /// Reads the lines to the end of the drawing area, without the bytes between two lines.
    pub fn read(self, memory: &Memory) -> Result<Vec<u8>, Fault> {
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
        self.depths.addresses(self.part)
    }

    /// The place has at least this part of the same buffer, and an image of the same size.
    pub fn contains(self, other: Self) -> bool {
        self.depths == other.depths
            && self.image_size == other.image_size
            && self.part.last_line >= other.part.last_line
            && self.part.lines >= other.part.lines
    }

    fn line(self, y: u32) -> PhysAddr {
        let Depths { buffer, first } = self.depths;
        PhysAddr(buffer.address.0 + (y * buffer.stride + first) * DEPTH_SIZE)
    }

    /// The bytes of a line in the memory.
    fn line_size(self) -> usize {
        self.used().len()
    }

    /// The bytes of a line of the image that are from the memory.
    fn used(self) -> Range<usize> {
        let byte = |pixel| (pixel * DEPTH_SIZE) as usize;
        byte(self.depths.first)..byte(self.part.last_line)
    }

    fn image_line(self) -> usize {
        (self.image_size.0 * DEPTH_SIZE) as usize
    }
}

impl Depths {
    /// A drawing area can end after the stride. Then the pixels of the area must have different
    /// addresses. See docs/hardware/graphics-engine.md#short-lines-of-depths
    pub fn new(state: &State, area: Area, part: Part) -> Result<Self, Fault> {
        let buffer = state.depth_buffer();
        // The stride has no effect on the first line.
        if part.lines == 1 || part.last_line <= buffer.stride {
            return Ok(Self { buffer, first: 0 });
        }
        let first = area.start.0;
        let depths = Self { buffer, first };
        let has_own_addresses = part.last_line - first <= buffer.stride;
        if has_own_addresses && !depths.have_a_color(state, area, part) {
            Ok(depths)
        } else {
            let what = "a drawing area that is wider than the stride of the depth buffer";
            Err(unsupported(what, buffer.stride))
        }
    }

    /// The draw can write a color between the first depth and the last one.
    fn have_a_color(self, state: &State, area: Area, part: Part) -> bool {
        let colors = state.color_buffer();
        let address = |(x, y): (u32, u32)| {
            let pixel = y * colors.stride + x;
            u64::from(colors.address.0) + u64::from(pixel) * colors.format.size() as u64
        };
        let written = address(area.start)..address((area.end.0 + 1, area.end.1));
        switches::writes(state) != [false; 4] && have_common_byte(&self.addresses(part), &written)
    }

    /// From the first byte to the last one of this part.
    pub fn addresses(self, part: Part) -> Range<u64> {
        let start = u64::from(self.buffer.address.0);
        let end = (part.lines - 1) * self.buffer.stride + part.last_line;
        start + u64::from(self.first * DEPTH_SIZE)..start + u64::from(end * DEPTH_SIZE)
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
            line[place.used()].copy_from_slice(depths);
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
            .flat_map(|line| &line[self.place.used()])
            .copied()
            .collect())
    }
}
