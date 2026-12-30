//! The window of the user. See docs/design.md#window

mod gpu_screen;
mod sdl_screen;

use crate::{
    controls::Controls,
    frame_times::FrameTime,
    graphics::Gpu,
    layout::{self, Layout},
    menu::{Item, Menu, Status, Text},
    menu_bar,
    pace::Pace,
    ppm,
    service::user::Input,
};
use gpu_screen::GpuScreen;
use psp_core::{
    buttons::{Buttons, Stick},
    machine::Machine,
    screen::WIDTH,
};
use sdl_screen::{Pixels, SdlScreen};
use sdl3::{EventPump, GamepadSubsystem, event::Event, gamepad::Gamepad};
use std::{
    error::Error,
    ops::ControlFlow,
    time::{Duration, Instant},
};

const SCALE: u32 = 2;

/// What draws the window.
enum Screen {
    Gpu(Box<GpuScreen>),
    Sdl(SdlScreen),
}

/// What a frame shows.
#[derive(Default)]
pub enum Picture {
    /// The screen is black.
    #[default]
    Off,
    /// The colors have 3 bytes for each pixel.
    Rgb(Vec<u8>),
    /// The renderer of the console put it into the screen image.
    Screen,
}

pub struct Window {
    screen: Screen,
    picture: Picture,
    events: EventPump,
    gamepads: GamepadSubsystem,
    /// SDL sends the buttons of a controller only while it is open.
    open_gamepads: Vec<Gamepad>,
    controls: Controls,
    /// The last item that the user started and that the run did not do yet.
    item: Option<Item>,
    start: Instant,
    pace: Pace,
    /// The end of the last frame, as a time since the start.
    last_end: Duration,
    last_frame: FrameTime,
    direct_pictures: u64,
    is_closed: bool,
}

impl Window {
    /// The renderer of SDL draws this window.
    pub fn open() -> Result<Self, Box<dyn Error>> {
        Self::with_screen(|window| Ok(Screen::Sdl(SdlScreen::new(window)?)))
    }

    /// The GPU draws this window. If it cannot, the renderer of SDL does it.
    pub fn open_on(gpu: &Gpu) -> Result<Self, Box<dyn Error>> {
        Self::with_screen(|window| match GpuScreen::new(gpu, window.clone()) {
            Ok(screen) => Ok(Screen::Gpu(Box::new(screen))),
            Err(error) => {
                eprintln!("warning: the renderer of SDL draws the window: {error}");
                Ok(Screen::Sdl(SdlScreen::new(window)?))
            }
        })
    }

    fn with_screen(
        make: impl FnOnce(sdl3::video::Window) -> Result<Screen, Box<dyn Error>>,
    ) -> Result<Self, Box<dyn Error>> {
        let sdl = sdl3::init()?;
        let (width, height) = (WIDTH as u32, layout::HEIGHT as u32);
        let window = sdl
            .video()?
            .window("PSP", width * SCALE, height * SCALE)
            .position_centered()
            .resizable()
            .build()?;
        Ok(Self {
            screen: make(window)?,
            picture: Picture::default(),
            events: sdl.event_pump()?,
            gamepads: sdl.gamepad()?,
            open_gamepads: Vec::new(),
            controls: Controls::default(),
            item: None,
            start: Instant::now(),
            pace: Pace::default(),
            last_end: Duration::ZERO,
            last_frame: FrameTime::default(),
            direct_pictures: 0,
            is_closed: false,
        })
    }

    /// The number that SDL gives to the window in its events.
    pub fn id(&self) -> u32 {
        self.screen.window().id()
    }

    /// All textures that the renderer of SDL made. A new picture must not add one.
    pub fn new_textures(&self) -> u64 {
        match &self.screen {
            Screen::Sdl(screen) => screen.texture.made(),
            Screen::Gpu(_) => 0,
        }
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

    /// Shows the present picture of the machine. If the GPU draws the window and has the picture,
    /// this does not use the memory of the machine. See docs/design.md#window
    pub fn show_machine(&mut self, machine: &Machine) -> Result<ControlFlow<()>, Box<dyn Error>> {
        let result = self.present(Picture::new(machine, self.uses_gpu())?);
        self.end_frame(result)
    }

    /// Shows a picture and does not wait. After an error, the window is closed.
    pub fn present(&mut self, picture: Picture) -> Result<(), Box<dyn Error>> {
        self.direct_pictures += u64::from(matches!(picture, Picture::Screen));
        self.set_picture(picture);
        self.show_again()
    }

    /// `show_again` shows it.
    pub fn set_picture(&mut self, picture: Picture) {
        self.picture = picture;
    }

    /// Shows the last picture with the present menu bar.
    pub fn show_again(&mut self) -> Result<(), Box<dyn Error>> {
        let menu = &self.controls.menu;
        let result = match (&mut self.screen, &self.picture) {
            (Screen::Gpu(screen), Picture::Screen) => screen.show_screen(menu),
            (Screen::Gpu(screen), picture) => screen.show(picture.rgb(), menu),
            (Screen::Sdl(screen), picture) => screen.show(picture.rgb(), menu),
        };
        self.is_closed |= result.is_err();
        result
    }

    pub fn is_closed(&self) -> bool {
        self.is_closed
    }

    /// The program can still save its files while the user does not see the window.
    pub fn hide(&self) {
        self.screen.window().clone().hide();
    }

    /// The pictures that came to the window without the memory of the machine.
    pub fn direct_pictures(&self) -> u64 {
        self.direct_pictures
    }

    /// Shows the picture of one frame, and waits for the end of the frame.
    pub fn show(&mut self, rgb: Option<&[u8]>) -> Result<ControlFlow<()>, Box<dyn Error>> {
        let menu = &self.controls.menu;
        let result = match &mut self.screen {
            Screen::Gpu(screen) => screen.show(rgb, menu),
            Screen::Sdl(screen) => screen.show(rgb, menu),
        };
        self.end_frame(result)
    }

    fn end_frame(
        &mut self,
        result: Result<(), Box<dyn Error>>,
    ) -> Result<ControlFlow<()>, Box<dyn Error>> {
        // After an error, `hold` must not try again and give the same error.
        self.is_closed |= result.is_err();
        result?;
        self.wait();
        self.read_events();
        Ok(if self.is_closed {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    }

    fn wait(&mut self) {
        let now = self.start.elapsed();
        let delay = self.pace.delay(now);
        std::thread::sleep(delay);
        let end = self.start.elapsed();
        self.last_frame = FrameTime {
            work: now.saturating_sub(self.last_end),
            complete: end.saturating_sub(self.last_end),
            is_late: delay.is_zero(),
        };
        self.last_end = end;
    }

    /// The times of the last frame. The work includes all that the run did since the frame before.
    pub fn last_frame(&self) -> FrameTime {
        self.last_frame
    }

    pub fn uses_gpu(&self) -> bool {
        matches!(self.screen, Screen::Gpu(_))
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

    /// The same for the other thread, with the stick.
    pub fn take_input(&mut self) -> Input {
        Input::take(&mut self.controls.input)
    }

    pub fn stick(&self) -> Stick {
        self.controls.input.stick()
    }

    /// Draws one picture and returns the contents of the window as a PPM file.
    pub fn capture(&mut self, rgb: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
        let Pixels { rgb, width, height } = self.read(rgb)?;
        Ok(ppm::encode(&rgb, width, height))
    }

    /// The same, without the menu bar.
    pub fn capture_picture(&mut self, rgb: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
        let Pixels { rgb, width, height } = self.read(rgb)?;
        let bar = height * menu_bar::HEIGHT / layout::HEIGHT;
        Ok(ppm::encode(&rgb[bar * width * 3..], width, height - bar))
    }

    /// The GPU cannot read the images of a window.
    fn read(&mut self, rgb: &[u8]) -> Result<Pixels, Box<dyn Error>> {
        match &mut self.screen {
            Screen::Sdl(screen) => screen.read(rgb, &self.controls.menu),
            Screen::Gpu(_) => Err("only the renderer of SDL can capture a window".into()),
        }
    }

    /// Tells if the window must show its picture again.
    pub fn read_events(&mut self) -> bool {
        let bar = bar(&self.controls.menu);
        let mut has_change = false;
        let layout = Layout::new(self.screen.window().size());
        for mut event in self.events.poll_iter() {
            if let Event::MouseButtonDown { x, y, .. } = &mut event {
                (*x, *y) = layout.find(*x, *y);
            }
            has_change |= matches!(event, Event::Window { .. });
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
                if let Screen::Sdl(screen) = &mut self.screen {
                    screen.texture.forget();
                }
            } else if let Event::GamepadRemoved { .. } = event {
                self.open_gamepads.retain(Gamepad::connected);
            }
        }
        has_change || bar != self::bar(&self.controls.menu)
    }
}

/// All that the user sees on the menu bar.
fn bar(menu: &Menu) -> (Vec<Text>, Option<String>, Option<Text>) {
    (menu.texts(), menu.message().map(str::to_owned), menu.note())
}

impl Picture {
    /// The picture uses the memory of the machine only if the screen image does not have it.
    pub fn new(machine: &Machine, uses_gpu: bool) -> Result<Self, Box<dyn Error>> {
        if uses_gpu && machine.show_picture()? {
            return Ok(Self::Screen);
        }
        Self::from_memory(machine)
    }

    pub fn from_memory(machine: &Machine) -> Result<Self, Box<dyn Error>> {
        Ok(machine.picture()?.map_or(Self::Off, Self::Rgb))
    }

    pub fn bytes(&self) -> usize {
        self.rgb().map_or(0, <[u8]>::len)
    }

    fn rgb(&self) -> Option<&[u8]> {
        match self {
            Self::Rgb(rgb) => Some(rgb),
            Self::Off | Self::Screen => None,
        }
    }
}

impl Screen {
    fn window(&self) -> &sdl3::video::Window {
        match self {
            Self::Gpu(screen) => screen.window(),
            Self::Sdl(screen) => screen.window(),
        }
    }
}
