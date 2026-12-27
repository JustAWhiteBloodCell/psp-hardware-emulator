//! The renderer of SDL draws the window. It also works without the GPU of the emulator.

use crate::{layout, menu::Menu, menu_bar, picture_texture::PictureTexture};
use psp_core::screen::WIDTH;
use sdl3::{
    pixels::{Color, PixelFormat},
    render::WindowCanvas,
    sys::render::SDL_LOGICAL_PRESENTATION_LETTERBOX,
    video::Window,
};
use std::error::Error;

pub struct SdlScreen {
    canvas: WindowCanvas,
    pub texture: PictureTexture,
}

/// The colors have 3 bytes for each pixel.
pub struct Pixels {
    pub rgb: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

impl SdlScreen {
    pub fn new(window: Window) -> Result<Self, Box<dyn Error>> {
        let mut canvas = window.into_canvas();
        let (width, height) = (WIDTH as u32, layout::HEIGHT as u32);
        canvas.set_logical_size(width, height, SDL_LOGICAL_PRESENTATION_LETTERBOX)?;
        Ok(Self {
            canvas,
            texture: PictureTexture::default(),
        })
    }

    pub fn window(&self) -> &Window {
        self.canvas.window()
    }

    pub fn show(&mut self, rgb: Option<&[u8]>, menu: &Menu) -> Result<(), Box<dyn Error>> {
        self.draw(rgb, menu)?;
        self.canvas.present();
        Ok(())
    }

    /// Draws the contents and reads them from the window.
    pub fn read(&mut self, rgb: &[u8], menu: &Menu) -> Result<Pixels, Box<dyn Error>> {
        self.draw(Some(rgb), menu)?;
        let surface = self
            .canvas
            .read_pixels(None)?
            .convert_format(PixelFormat::RGB24)?;
        let (width, height) = (surface.width() as usize, surface.height() as usize);
        let pitch = surface.pitch() as usize;
        let rgb = surface.with_lock(|bytes| {
            let lines = bytes.chunks(pitch).map(|line| &line[..width * 3]);
            lines.flatten().copied().collect()
        });
        Ok(Pixels { rgb, width, height })
    }

    /// No picture is a black screen.
    fn draw(&mut self, rgb: Option<&[u8]>, menu: &Menu) -> Result<(), Box<dyn Error>> {
        self.canvas.set_draw_color(Color::BLACK);
        self.canvas.clear();
        menu_bar::draw(&mut self.canvas, menu)?;
        if let Some(rgb) = rgb {
            let texture = self.texture.update(&self.canvas, rgb)?;
            self.canvas.copy(texture, None, menu_bar::picture_place())?;
        }
        Ok(())
    }
}
