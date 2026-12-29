//! Textures and their palette.

use super::{PALETTE_SIZE, State};
use crate::{
    address::PhysAddr, fault::Fault, graphics_engine::command, memory::Memory, screen::PixelFormat,
};

/// The bit of the filter for a smaller picture that lets the GE use the smaller levels.
const USES_LEVELS: u32 = 4;

/// One size of the texture. All numbers are in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureLevel {
    pub address: PhysAddr,
    pub stride: u32,
    pub width: u32,
    pub height: u32,
}

/// The numbers are in docs/hardware/graphics-engine.md#texture.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the GE has an independent bit for each one"
)]
pub struct Texture {
    pub format: u32,
    pub is_swizzled: bool,
    pub has_palette_for_each_level: bool,
    pub last_level: u32,
    pub minify: u32,
    pub magnify: u32,
    pub is_clamped: (bool, bool),
    pub level_mode: u32,
    /// In 1/16 of a level.
    pub level_bias: i8,
    pub level_slope: f32,
    pub effect: u32,
    pub uses_alpha: bool,
    pub doubles_color: bool,
    pub environment_color: u32,
}

impl Texture {
    /// The GE uses only the first level if the filter does not use the others.
    pub fn last_used_level(&self) -> u32 {
        if self.minify & USES_LEVELS == 0 {
            0
        } else {
            self.last_level
        }
    }
}

/// How the GE makes the texture coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureMapping {
    pub mode: u32,
    pub projection: u32,
    /// The two lights of the environment map.
    pub lights: (u32, u32),
    pub scale: (f32, f32),
    pub offset: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub address: PhysAddr,
    pub format: PixelFormat,
    pub shift: u32,
    pub mask: u32,
    pub start: u32,
}

/// A load has blocks of 32 bytes, and it stops at the end of the palette.
pub(in crate::graphics_engine) fn palette_load_size(blocks: u32) -> usize {
    PALETTE_SIZE.min(blocks as usize * 32)
}

impl State {
    /// Returns `None` when textures are off.
    pub fn texture(&self) -> Option<Texture> {
        let bit = |number, bit| self.bits(number, bit, 1) != 0;
        self.flag(command::TEXTURE_ON).then(|| Texture {
            format: self.bits(command::TEXTURE_FORMAT, 0, 4),
            is_swizzled: bit(command::TEXTURE_MODE, 0),
            has_palette_for_each_level: bit(command::TEXTURE_MODE, 8),
            last_level: self.bits(command::TEXTURE_MODE, 16, 3),
            minify: self.bits(command::TEXTURE_FILTER, 0, 3),
            magnify: self.bits(command::TEXTURE_FILTER, 8, 1),
            is_clamped: (
                bit(command::TEXTURE_CLAMP, 0),
                bit(command::TEXTURE_CLAMP, 8),
            ),
            level_mode: self.bits(command::TEXTURE_LEVEL, 0, 2),
            level_bias: self.bits(command::TEXTURE_LEVEL, 16, 8) as i8,
            level_slope: self.float(command::TEXTURE_LEVEL_SLOPE),
            effect: self.bits(command::TEXTURE_EFFECT, 0, 3),
            uses_alpha: bit(command::TEXTURE_EFFECT, 8),
            doubles_color: bit(command::TEXTURE_EFFECT, 16),
            environment_color: self.argument(command::TEXTURE_COLOR),
        })
    }

    /// The index is 0 to 7.
    pub fn texture_level(&self, index: u8) -> TextureLevel {
        let stride = command::TEXTURE_STRIDE + index;
        let size = |first| 1 << self.bits(command::TEXTURE_SIZE + index, first, 4);
        TextureLevel {
            address: self.address(command::TEXTURE_ADDRESS + index, stride),
            stride: self.bits(stride, 0, 16),
            width: size(0),
            height: size(8),
        }
    }

    pub fn texture_mapping(&self) -> TextureMapping {
        let bits = |number, first| self.bits(number, first, 2);
        TextureMapping {
            mode: bits(command::TEXTURE_MAPPING, 0),
            projection: bits(command::TEXTURE_MAPPING, 8),
            lights: (
                bits(command::TEXTURE_MAPPING_LIGHTS, 0),
                bits(command::TEXTURE_MAPPING_LIGHTS, 8),
            ),
            scale: self.floats::<2>(command::TEXTURE_SCALE).into(),
            offset: self.floats::<2>(command::TEXTURE_OFFSET).into(),
        }
    }

    /// Loads the bytes at the start of the palette. The other bytes keep their values.
    pub(in crate::graphics_engine) fn load_palette(
        &mut self,
        size: usize,
        memory: &Memory,
    ) -> Result<(), Fault> {
        let bytes = memory.slice(self.palette().address, size)?;
        self.palette[..size].copy_from_slice(bytes);
        Ok(())
    }

    /// The colors that the last loads copied from the memory.
    pub fn palette_data(&self) -> &[u8; PALETTE_SIZE] {
        &self.palette
    }

    pub fn palette(&self) -> Palette {
        let bits = |first, count| self.bits(command::PALETTE_FORMAT, first, count);
        Palette {
            address: self.address(command::PALETTE_ADDRESS, command::PALETTE_ADDRESS_HIGH),
            format: self.pixel_format(command::PALETTE_FORMAT),
            shift: bits(2, 5),
            mask: bits(8, 8),
            start: bits(16, 5) * 16,
        }
    }
}
