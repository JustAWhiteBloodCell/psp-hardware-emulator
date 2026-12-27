//! The texture that shows the picture in the window. A new one for each picture has a cost.

use psp_core::screen::{HEIGHT, WIDTH};
use sdl3::{
    pixels::PixelFormat,
    render::{ScaleMode, Texture, WindowCanvas},
};
use std::error::Error;

/// The renderer of SDL destroys its textures at its own end.
#[derive(Default)]
pub struct PictureTexture {
    texture: Option<Texture>,
    made: u64,
}

impl PictureTexture {
    /// All textures since the start.
    pub fn made(&self) -> u64 {
        self.made
    }

    /// The next picture gets a new texture, because SDL lost this one.
    pub fn forget(&mut self) {
        self.texture = None;
    }

    /// The texture with the pixels of a new picture. Always use the same canvas.
    pub fn update(
        &mut self,
        canvas: &WindowCanvas,
        rgb: &[u8],
    ) -> Result<&Texture, Box<dyn Error>> {
        let mut texture = if let Some(texture) = self.texture.take() {
            texture
        } else {
            self.made += 1;
            new_texture(canvas)?
        };
        texture.update(None, rgb, WIDTH * 3)?;
        Ok(self.texture.insert(texture))
    }
}

fn new_texture(canvas: &WindowCanvas) -> Result<Texture, Box<dyn Error>> {
    let textures = canvas.texture_creator();
    let (width, height) = (WIDTH as u32, HEIGHT as u32);
    let mut texture = textures.create_texture_streaming(PixelFormat::RGB24, width, height)?;
    texture.set_scale_mode(ScaleMode::Nearest);
    Ok(texture)
}
