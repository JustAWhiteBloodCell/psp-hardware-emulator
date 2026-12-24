use crate::ppm;
use psp_core::screen::{HEIGHT, WIDTH};
use sdl3::{
    EventPump,
    event::Event,
    pixels::{Color, PixelFormat},
    render::{ScaleMode, WindowCanvas},
    sys::render::SDL_LOGICAL_PRESENTATION_LETTERBOX,
};
use std::{error::Error, time::Duration};

const SCALE: u32 = 2;
const FRAME: Duration = Duration::from_millis(16);

pub struct Window {
    canvas: WindowCanvas,
    events: EventPump,
}

impl Window {
    pub fn open() -> Result<Self, Box<dyn Error>> {
        let sdl = sdl3::init()?;
        let (width, height) = (WIDTH as u32, HEIGHT as u32);
        let window = sdl
            .video()?
            .window("PSP", width * SCALE, height * SCALE)
            .position_centered()
            .resizable()
            .build()?;
        let mut canvas = window.into_canvas();
        canvas.set_logical_size(width, height, SDL_LOGICAL_PRESENTATION_LETTERBOX)?;
        Ok(Self {
            canvas,
            events: sdl.event_pump()?,
        })
    }

    /// Show one picture until the user closes the window.
    pub fn run(&mut self, rgb: &[u8]) -> Result<(), Box<dyn Error>> {
        while !self.closed() {
            self.draw(rgb)?;
            self.canvas.present();
            std::thread::sleep(FRAME);
        }
        Ok(())
    }

    /// Draw one picture and return the window contents as a PPM file.
    pub fn capture(&mut self, rgb: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
        self.draw(rgb)?;
        let surface = self
            .canvas
            .read_pixels(None)?
            .convert_format(PixelFormat::RGB24)?;
        let (width, height) = (surface.width() as usize, surface.height() as usize);
        let pitch = surface.pitch() as usize;
        let pixels = surface.with_lock(|bytes| {
            bytes
                .chunks(pitch)
                .flat_map(|line| &line[..width * 3])
                .copied()
                .collect::<Vec<u8>>()
        });
        Ok(ppm::encode(&pixels, width, height))
    }

    fn closed(&mut self) -> bool {
        self.events
            .poll_iter()
            .any(|event| matches!(event, Event::Quit { .. }))
    }

    fn draw(&mut self, rgb: &[u8]) -> Result<(), Box<dyn Error>> {
        let textures = self.canvas.texture_creator();
        let mut texture =
            textures.create_texture_streaming(PixelFormat::RGB24, WIDTH as u32, HEIGHT as u32)?;
        texture.set_scale_mode(ScaleMode::Nearest);
        texture.update(None, rgb, WIDTH * 3)?;
        self.canvas.set_draw_color(Color::BLACK);
        self.canvas.clear();
        self.canvas.copy(&texture, None, None)?;
        Ok(())
    }
}
