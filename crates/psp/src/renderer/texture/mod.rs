//! Reads a texture from the memory. See docs/hardware/graphics-engine.md#texture-data.

mod blocks;
mod layout;

use super::switches::unsupported;
use blocks::BlockKind;
use layout::Layout;
use psp_core::{
    fault::Fault,
    graphics_engine::{
        state::{Palette, TextureLevel},
        texture_memory,
    },
    memory::Memory,
    screen::PixelFormat,
};

/// The GE uses 9 bits of a texel coordinate.
const LARGEST_SIDE: u32 = 512;

pub struct Source<'a> {
    pub format: u32,
    pub is_swizzled: bool,
    pub level: TextureLevel,
    pub palette: Palette,
    /// The number of the level, if each level has its own palette. If not, it is 0.
    pub palette_level: u32,
    pub colors: &'a [u8; 1024],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Texels {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha, line by line from the top.
    pub rgba: Vec<u8>,
}

enum Format {
    Color(PixelFormat),
    /// An index of 4, 8, 16 or 32 bits.
    Index(u32),
    Blocks(BlockKind),
}

impl Source<'_> {
    pub fn read(&self, memory: &Memory) -> Result<Texels, Fault> {
        let width = self.level.width.min(LARGEST_SIDE);
        let height = self.level.height.min(LARGEST_SIDE);
        let format = format(self.format)?;
        let rgba = match format {
            Format::Color(format) => self.read_texels(
                format.size() as u32 * 8,
                (width, height),
                memory,
                |_, bytes| format.rgba(bytes),
            )?,
            Format::Index(bits) => {
                self.read_texels(bits, (width, height), memory, |x, bytes| {
                    self.color(bits, index(bits, x, bytes))
                })?
            }
            Format::Blocks(kind) => blocks::read(kind, &self.level, (width, height), memory)?,
        };
        Ok(Texels {
            width,
            height,
            rgba,
        })
    }

    /// `color` gets the X coordinate and the bytes from the start of the texel.
    fn read_texels(
        &self,
        bits: u32,
        (width, height): (u32, u32),
        memory: &Memory,
        color: impl Fn(u32, &[u8]) -> [u8; 4],
    ) -> Result<Vec<u8>, Fault> {
        let layout = Layout::new(bits, self.level.stride, self.is_swizzled);
        let size = layout.size(width, height);
        let bytes = texture_memory::read(memory, self.level.address, size)?;
        let texels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        Ok(texels
            .flat_map(|(x, y)| color(x, &bytes[layout.offset(x, y)..]))
            .collect())
    }

    /// The GE does not add the start to the index. It uses the bits of both. The number of the level
    /// is above the bits of the index.
    fn color(&self, bits: u32, index: u32) -> [u8; 4] {
        let Palette {
            format,
            shift,
            mask,
            start,
            ..
        } = self.palette;
        let size = format.size();
        let place = index.checked_shr(shift).unwrap_or(0) & mask | start;
        let first = if bits <= 8 {
            self.palette_level << bits
        } else {
            0
        };
        let at = (first + place) as usize * size % self.colors.len();
        format.rgba(&self.colors[at..at + size])
    }
}

fn format(number: u32) -> Result<Format, Fault> {
    Ok(match number {
        0 => Format::Color(PixelFormat::Rgb565),
        1 => Format::Color(PixelFormat::Rgba5551),
        2 => Format::Color(PixelFormat::Rgba4444),
        3 => Format::Color(PixelFormat::Rgba8888),
        4 => Format::Index(4),
        5 => Format::Index(8),
        6 => Format::Index(16),
        7 => Format::Index(32),
        8 => Format::Blocks(BlockKind::Dxt1),
        9 => Format::Blocks(BlockKind::Dxt3),
        10 => Format::Blocks(BlockKind::Dxt5),
        _ => return Err(unsupported("the texture format", number)),
    })
}

fn index(bits: u32, x: u32, bytes: &[u8]) -> u32 {
    let byte = |at: usize| u32::from(bytes[at]);
    match bits {
        4 => byte(0) >> (x % 2 * 4) & 0xF,
        8 => byte(0),
        16 => byte(0) | byte(1) << 8,
        _ => byte(0) | byte(1) << 8 | byte(2) << 16 | byte(3) << 24,
    }
}
