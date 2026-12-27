use crate::{
    controls::Controls,
    layout::{self, Layout},
    menu::{Item, Status},
    menu_bar,
    pace::Pace,
    picture_texture::PictureTexture,
    ppm,
};
use psp_core::{
    buttons::{Buttons, Stick},
    screen::WIDTH,
};
use sdl3::{
    EventPump, GamepadSubsystem,
    event::Event,
    gamepad::Gamepad,
    pixels::{Color, PixelFormat},
    render::WindowCanvas,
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
    /// The last item that the user started and that the run did not do yet.
    item: Option<Item>,
    start: Instant,
    pace: Pace,
    texture: PictureTexture,
    is_closed: bool,
}

impl Window {
    pub fn open() -> Result<Self, Box<dyn Error>> {
        let sdl = sdl3::init()?;
        let (width, height) = (WIDTH as u32, layout::HEIGHT as u32);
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
            item: None,
            start: Instant::now(),
            pace: Pace::default(),
            texture: PictureTexture::default(),
            is_closed: false,
        })
    }

    /// The number that SDL gives to the window in its events.
    pub fn id(&self) -> u32 {
        self.canvas.window().id()
    }

    /// All textures that the window made. A new picture must not add one.
    pub fn new_textures(&self) -> u64 {
        self.texture.made()
    }

    /// Shows one picture until the user closes the window. No picture is a black screen. There is
    /// no run now, so the menu can only end the program.
    pub fn hold(&mut self, rgb: Option<&[u8]>) -> Result<(), Box<dyn Error>> {
        while !self.is_closed {
            self.show_status(Status::default());
            if self.show(rgb)?.is_break() {
                break;
            }
        }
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

    /// Changes the menu bar to agree with the console. Call it one time for each frame.
    pub fn show_status(&mut self, status: Status) {
        self.controls.menu.show(status);
    }

    /// Shows a text on the menu bar until the next click or key of the menu.
    pub fn show_message(&mut self, text: &str) {
        self.controls.menu.show_message(text);
    }

    pub fn show_saved(&mut self) {
        self.controls.menu.show_saved();
    }

    /// The item that the user started since the last call. The window does "End" itself.
    pub fn take_item(&mut self) -> Option<Item> {
        self.item.take()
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
        let bar = height * menu_bar::HEIGHT / layout::HEIGHT;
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
        let layout = Layout::new(self.canvas.window().size());
        for mut event in self.events.poll_iter() {
            if let Event::MouseButtonDown { x, y, .. } = &mut event {
                (*x, *y) = layout.find(*x, *y);
            }
            match self.controls.handle(&event) {
                Some(Item::End) => self.is_closed = true,
                Some(item @ (Item::Stick | Item::Disc | Item::Save | Item::Load)) => {
                    self.item = Some(item);
                }
                // "Power" is one of the buttons.
                Some(Item::Power) | None => {}
            }
            if let Event::Quit { .. } = event {
                self.is_closed = true;
            } else if let Event::GamepadAdded { which, .. } = event {
                match self.gamepads.open(which) {
                    Ok(gamepad) => self.open_gamepads.push(gamepad),
                    Err(error) => eprintln!("warning: cannot use the controller: {error}"),
                }
            } else if let Event::RenderDeviceReset { .. } = event {
                self.texture.forget();
            } else if let Event::GamepadRemoved { .. } = event {
                self.open_gamepads.retain(Gamepad::connected);
            }
        }
    }

    /// Makes the picture black and draws the bar.
    fn clear(&mut self) -> Result<(), sdl3::Error> {
        self.canvas.set_draw_color(Color::BLACK);
        self.canvas.clear();
        menu_bar::draw(&mut self.canvas, &self.controls.menu)
    }

    fn draw(&mut self, rgb: &[u8]) -> Result<(), Box<dyn Error>> {
        self.clear()?;
        let texture = self.texture.update(&self.canvas, rgb)?;
        self.canvas.copy(texture, None, menu_bar::picture_place())?;
        Ok(())
    }
}
