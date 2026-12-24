//! Reads a texture from the memory. See docs/hardware/graphics-engine.md#texture-data.

use psp_core::{
    fault::Fault,
    graphics_engine::state::{Palette, TextureLevel},
    memory::Memory,
};

pub struct Source<'a> {
    pub format: u32,
    pub is_swizzled: bool,
    pub level: TextureLevel,
    pub palette: Palette,
    pub colors: &'a [u8; 1024],
}

#[derive(Debug, PartialEq, Eq)]
pub struct Texels {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha, line by line from the top.
    pub rgba: Vec<u8>,
}

impl Source<'_> {
    pub fn read(&self, _memory: &Memory) -> Result<Texels, Fault> {
        Ok(Texels {
            width: self.level.width,
            height: self.level.height,
            rgba: Vec::new(),
        })
    }
}
