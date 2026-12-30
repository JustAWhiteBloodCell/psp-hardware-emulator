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
use std::borrow::Cow;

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

/// The bytes of one level, and all settings that change its texels. The addresses have no effect.
/// The comparison examines the settings first, because they are short.
#[derive(PartialEq, Eq)]
pub struct Contents<'a> {
    format: Format<'a>,
    is_swizzled: bool,
    width: u32,
    height: u32,
    stride: u32,
    bytes: Cow<'a, [u8]>,
}

/// The palette of a level.
#[derive(PartialEq, Eq)]
struct Colors<'a> {
    format: PixelFormat,
    shift: u32,
    mask: u32,
    start: u32,
    level: u32,
    data: Cow<'a, [u8]>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Texels {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha, line by line from the top.
    pub rgba: Vec<u8>,
}

#[derive(PartialEq, Eq)]
enum Format<'a> {
    Color(PixelFormat),
    /// An index of 4, 8, 16 or 32 bits.
    Index(u32, Colors<'a>),
    Blocks(BlockKind),
}

impl<'a> Source<'a> {
    pub fn read(&self, memory: &'a Memory) -> Result<Contents<'a>, Fault> {
        let width = self.level.width.min(LARGEST_SIDE);
        let height = self.level.height.min(LARGEST_SIDE);
        let format = self.format()?;
        let stride = self.level.stride;
        let layout = |bits| Layout::new(bits, stride, self.is_swizzled);
        let size = match &format {
            Format::Color(format) => layout(format.size() as u32 * 8).size(width, height),
            Format::Index(bits, _) => layout(*bits).size(width, height),
            &Format::Blocks(kind) => blocks::size(kind, stride, (width, height)),
        };
        Ok(Contents {
            format,
            is_swizzled: self.is_swizzled,
            width,
            height,
            stride,
            bytes: texture_memory::read(memory, self.level.address, size)?,
        })
    }

    fn format(&self) -> Result<Format<'a>, Fault> {
        Ok(match self.format {
            0 => Format::Color(PixelFormat::Rgb565),
            1 => Format::Color(PixelFormat::Rgba5551),
            2 => Format::Color(PixelFormat::Rgba4444),
            3 => Format::Color(PixelFormat::Rgba8888),
            4 => Format::Index(4, self.colors()),
            5 => Format::Index(8, self.colors()),
            6 => Format::Index(16, self.colors()),
            7 => Format::Index(32, self.colors()),
            8 => Format::Blocks(BlockKind::Dxt1),
            9 => Format::Blocks(BlockKind::Dxt3),
            10 => Format::Blocks(BlockKind::Dxt5),
            number => return Err(unsupported("the texture format", number)),
        })
    }

    fn colors(&self) -> Colors<'a> {
        Colors {
            format: self.palette.format,
            shift: self.palette.shift,
            mask: self.palette.mask,
            start: self.palette.start,
            level: self.palette_level,
            data: Cow::Borrowed(self.colors),
        }
    }
}

impl Texels {
    pub fn is_opaque(&self) -> bool {
        let texels = self.rgba.as_chunks::<4>().0;
        texels.iter().all(|&[.., alpha]| alpha == 0xFF)
    }
}

impl Contents<'_> {
    pub fn decode(&self) -> Texels {
        let rgba = match &self.format {
            Format::Color(format) => {
                self.texels(format.size() as u32 * 8, |_, bytes| format.rgba(bytes))
            }
            &Format::Index(bits, ref colors) => {
                self.texels(bits, |x, bytes| colors.color(bits, index(bits, x, bytes)))
            }
            &Format::Blocks(kind) => {
                blocks::decode(kind, self.stride, (self.width, self.height), &self.bytes)
            }
        };
        Texels {
            width: self.width,
            height: self.height,
            rgba,
        }
    }

    /// The width and the height after the decoding.
    pub fn texels_size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The number of bytes in the memory of the host.
    pub fn size(&self) -> usize {
        let colors = match &self.format {
            Format::Index(_, colors) => colors.data.len(),
            Format::Color(_) | Format::Blocks(_) => 0,
        };
        self.bytes.len() + colors
    }

    pub fn into_owned(self) -> Contents<'static> {
        let format = match self.format {
            Format::Color(format) => Format::Color(format),
            Format::Index(bits, colors) => Format::Index(bits, colors.into_owned()),
            Format::Blocks(kind) => Format::Blocks(kind),
        };
        Contents {
            format,
            bytes: Cow::Owned(self.bytes.into_owned()),
            ..self
        }
    }

    /// `color` gets the X coordinate and the bytes from the start of the texel.
    fn texels(&self, bits: u32, color: impl Fn(u32, &[u8]) -> [u8; 4]) -> Vec<u8> {
        let layout = Layout::new(bits, self.stride, self.is_swizzled);
        let texels = (0..self.height).flat_map(|y| (0..self.width).map(move |x| (x, y)));
        texels
            .flat_map(|(x, y)| color(x, &self.bytes[layout.offset(x, y)..]))
            .collect()
    }
}

impl Colors<'_> {
    fn into_owned(self) -> Colors<'static> {
        Colors {
            data: Cow::Owned(self.data.into_owned()),
            ..self
        }
    }

    /// The GE does not add the start to the index. It uses the bits of both. The number of the level
    /// is above the bits of the index.
    fn color(&self, bits: u32, index: u32) -> [u8; 4] {
        let size = self.format.size();
        let place = index.checked_shr(self.shift).unwrap_or(0) & self.mask | self.start;
        let first = if bits <= 8 { self.level << bits } else { 0 };
        let at = (first + place) as usize * size % self.data.len();
        self.format.rgba(&self.data[at..at + size])
    }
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
