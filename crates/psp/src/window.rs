use crate::{controls::Controls, menu::Item, menu_bar, pace::Pace, ppm};
use psp_core::{
    buttons::{Buttons, Stick},
    screen::{HEIGHT, WIDTH},
};
use sdl3::{
    EventPump, GamepadSubsystem,
    event::Event,
    gamepad::Gamepad,
    pixels::{Color, PixelFormat},
    render::{ScaleMode, WindowCanvas},
    sys::render::SDL_LOGICAL_PRESENTATION_LETTERBOX,
};
use std::{error::Error, ops::ControlFlow, time::Instant};

const SCALE: u32 = 2;

pub struct Window {
    canvas: WindowCanvas,
    events: EventPump,
    gamepads: GamepadSubsystem,
    /// SDL sends the buttons of a controller only while it is open.
    open_gamepads: Vec<Gamepad>,
    controls: Controls,
    start: Instant,
    pace: Pace,
    is_closed: bool,
}

impl Window {
    pub fn open() -> Result<Self, Box<dyn Error>> {
        let sdl = sdl3::init()?;
        let (width, height) = (WIDTH as u32, (menu_bar::HEIGHT + HEIGHT) as u32);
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
            gamepads: sdl.gamepad()?,
            open_gamepads: Vec::new(),
            controls: Controls::default(),
            start: Instant::now(),
            pace: Pace::default(),
            is_closed: false,
        })
    }

    /// Shows one picture until the user closes the window. No picture is a black screen.
    pub fn hold(&mut self, rgb: Option<&[u8]>) -> Result<(), Box<dyn Error>> {
        while !self.is_closed && self.show(rgb)?.is_continue() {}
        Ok(())
    }

    /// Shows the picture of one frame, and waits for the end of the frame.
    pub fn show(&mut self, rgb: Option<&[u8]>) -> Result<ControlFlow<()>, Box<dyn Error>> {
        match rgb {
            Some(rgb) => self.draw(rgb)?,
            None => self.clear()?,
        }
        self.canvas.present();
        std::thread::sleep(self.pace.delay(self.start.elapsed()));
        self.handle_events();
        Ok(if self.is_closed {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    }

    /// The buttons that the user pressed since the last call.
    pub fn take_buttons(&mut self) -> Buttons {
        self.controls.input.take()
    }

    pub fn stick(&self) -> Stick {
        self.controls.input.stick()
    }

    /// Draws one picture and returns the contents of the window as a PPM file.
    pub fn capture(&mut self, rgb: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
        let (pixels, width, height) = self.read_window(rgb)?;
        Ok(ppm::encode(&pixels, width, height))
    }

    /// The same, without the menu bar.
    pub fn capture_picture(&mut self, rgb: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
        let (pixels, width, height) = self.read_window(rgb)?;
        let bar = height * menu_bar::HEIGHT / (menu_bar::HEIGHT + HEIGHT);
        let picture = &pixels[bar * width * 3..];
        Ok(ppm::encode(picture, width, height - bar))
    }

    /// The pixels, the width and the height.
    fn read_window(&mut self, rgb: &[u8]) -> Result<(Vec<u8>, usize, usize), Box<dyn Error>> {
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
                .collect()
        });
        Ok((pixels, width, height))
    }

    fn handle_events(&mut self) {
        for mut event in self.events.poll_iter() {
            if let Event::MouseButtonDown { .. } = event {
                event.convert_coords(&self.canvas);
            }
            match self.controls.handle(&event) {
                Some(Item::End) => self.is_closed = true,
                None => {}
            }
            if let Event::Quit { .. } = event {
                self.is_closed = true;
            } else if let Event::GamepadAdded { which, .. } = event {
                match self.gamepads.open(which) {
                    Ok(gamepad) => self.open_gamepads.push(gamepad),
                    Err(error) => eprintln!("warning: cannot use the controller: {error}"),
                }
            } else if let Event::GamepadRemoved { .. } = event {
                self.open_gamepads.retain(Gamepad::connected);
            }
        }
    }

    /// Makes the picture black and draws the bar.
    fn clear(&mut self) -> Result<(), sdl3::Error> {
        self.canvas.set_draw_color(Color::BLACK);
        self.canvas.clear();
        menu_bar::draw(&mut self.canvas, &self.controls.menu.texts())
    }

    fn draw(&mut self, rgb: &[u8]) -> Result<(), Box<dyn Error>> {
        let textures = self.canvas.texture_creator();
        let mut texture =
            textures.create_texture_streaming(PixelFormat::RGB24, WIDTH as u32, HEIGHT as u32)?;
        texture.set_scale_mode(ScaleMode::Nearest);
        texture.update(None, rgb, WIDTH * 3)?;
        self.clear()?;
        self.canvas
            .copy(&texture, None, menu_bar::picture_place())?;
        Ok(())
    }
}
