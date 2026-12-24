//! Textures and their palette.

use super::State;
use crate::{address::PhysAddr, screen::PixelFormat};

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

impl State {
    /// Returns `None` when textures are off.
    pub fn texture(&self) -> Option<Texture> {
        todo!()
    }

    /// The index is 0 to 7.
    pub fn texture_level(&self, _index: u8) -> TextureLevel {
        todo!()
    }

    pub fn texture_mapping(&self) -> TextureMapping {
        todo!()
    }

    pub fn palette(&self) -> Palette {
        todo!()
    }
}
