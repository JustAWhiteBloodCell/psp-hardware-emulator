//! The menu bar and the picture as images of the GPU. See docs/design.md#window

use crate::{
    layout::{Layout, Place},
    menu::Menu,
    menu_bar,
    renderer::screen_image::ScreenImage,
};
use gpu::{Image, KeptUpload, Kind};
use psp_core::screen::{HEIGHT, WIDTH};
use sdl3::{
    gpu::{BlitInfo, ColorTargetInfo, CommandBuffer, Device, Filter, LoadOp, StoreOp, Texture},
    pixels::{Color, PixelFormat},
    render::SurfaceCanvas,
    surface::Surface,
};
use std::{error::Error, rc::Rc};

pub struct Contents {
    device: Device,
    bar: Bar,
    picture: Image,
    screen: Rc<ScreenImage>,
    source: Source,
    rgba: Vec<u8>,
    upload: KeptUpload,
}

/// Where the picture of this frame is.
enum Source {
    /// The screen is black.
    Off,
    /// The pixels came from the memory of the console.
    Memory,
    /// The renderer of the console made the image.
    Screen,
}

/// The bar changes only if the user or the console changes the menu.
struct Bar {
    canvas: SurfaceCanvas<'static>,
    /// The pixels that the image has.
    rgb: Vec<u8>,
    image: Image,
}

impl Contents {
    pub fn new(device: &Device) -> Result<Self, Box<dyn Error>> {
        let (width, bar, picture) = (WIDTH as u32, menu_bar::HEIGHT as u32, HEIGHT as u32);
        let surface = Surface::new(width, bar, PixelFormat::RGB24)?;
        Ok(Self {
            device: device.clone(),
            bar: Bar {
                canvas: surface.into_canvas()?,
                rgb: Vec::new(),
                image: Image::new(device, Kind::Color, width, bar)?,
            },
            picture: Image::new(device, Kind::Color, width, picture)?,
            screen: Rc::default(),
            source: Source::Off,
            rgba: Vec::new(),
            upload: KeptUpload::default(),
        })
    }

    /// The renderer of the console shows its pictures in this image.
    #[must_use]
    pub fn with_screen(self, screen: Rc<ScreenImage>) -> Self {
        Self { screen, ..self }
    }

    /// Gives the GPU the pixels of a new frame.
    pub fn update(&mut self, rgb: Option<&[u8]>, menu: &Menu) -> Result<(), Box<dyn Error>> {
        self.update_bar(menu)?;
        self.source = Source::Off;
        if let Some(rgb) = rgb {
            add_alpha(rgb, &mut self.rgba);
            self.picture.upload_with(&mut self.upload, &self.rgba)?;
            self.source = Source::Memory;
        }
        Ok(())
    }

    /// The same for a picture that the renderer of the console put into the screen image.
    pub fn update_from_screen(&mut self, menu: &Menu) -> Result<(), Box<dyn Error>> {
        self.update_bar(menu)?;
        self.source = Source::Screen;
        Ok(())
    }

    fn update_bar(&mut self, menu: &Menu) -> Result<(), Box<dyn Error>> {
        let bar = &mut self.bar;
        if bar.draw(menu)? {
            add_alpha(&bar.rgb, &mut self.rgba);
            bar.image.upload_with(&mut self.upload, &self.rgba)?;
        }
        Ok(())
    }

    /// Draws the bar and the picture in the middle of the texture. All other pixels are black.
    pub fn draw(&self, command: &CommandBuffer, texture: &Texture<'_>) -> Result<(), gpu::Error> {
        let black = ColorTargetInfo::default()
            .with_texture(texture)
            .with_load_op(LoadOp::CLEAR)
            .with_store_op(StoreOp::STORE)
            .with_clear_color(Color::BLACK);
        let pass = self.device.begin_render_pass(command, &[black], None)?;
        self.device.end_render_pass(pass);
        let (bar, picture) = Layout::new((texture.width(), texture.height())).places();
        copy(command, &self.bar.image, texture, bar);
        match self.source {
            Source::Off => {}
            Source::Memory => copy(command, &self.picture, texture, picture),
            Source::Screen => {
                self.screen
                    .look(|image| copy(command, image, texture, picture));
            }
        }
        Ok(())
    }
}

impl Bar {
    /// Tells if the pixels changed.
    fn draw(&mut self, menu: &Menu) -> Result<bool, sdl3::Error> {
        menu_bar::draw(&mut self.canvas, menu)?;
        self.canvas.present();
        let surface = self.canvas.surface();
        let pitch = surface.pitch() as usize;
        Ok(surface.with_lock(|bytes| {
            let lines = bytes.chunks(pitch).map(|line| &line[..WIDTH * 3]);
            if lines.clone().eq(self.rgb.chunks(WIDTH * 3)) {
                return false;
            }
            self.rgb = lines.flatten().copied().collect();
            true
        }))
    }
}

fn add_alpha(rgb: &[u8], rgba: &mut Vec<u8>) {
    rgba.resize(rgb.len() / 3 * 4, 0);
    let pixels = rgba.as_chunks_mut().0.iter_mut().zip(rgb.as_chunks().0);
    for (pixel, &[red, green, blue]) in pixels {
        *pixel = [red, green, blue, 0xFF];
    }
}

/// A very small window has no space for the bar.
fn copy(command: &CommandBuffer, image: &Image, texture: &Texture<'_>, place: Place) {
    if place.width == 0 || place.height == 0 {
        return;
    }
    let source = image.texture();
    command.blit_texture(
        BlitInfo::default()
            .with_source_texture(source)
            .with_source_region(0, 0, 0, source.width(), source.height())
            .with_destination_texture(texture)
            .with_destination_region(0, place.x, place.y, place.width, place.height)
            .with_load_op(LoadOp::LOAD)
            .with_filter(Filter::Nearest),
    );
}
