//! Changes the keys and the controller of the user into the buttons of the PSP.

use psp_core::buttons::{Button, Buttons};
use sdl3::{event::Event, gamepad::Button as PadButton, keyboard::Scancode};

/// The keys are positions on a US keyboard, so a different layout does not move them.
pub const KEYS: [(Scancode, Button); 17] = [
    (Scancode::Up, Button::Up),
    (Scancode::Right, Button::Right),
    (Scancode::Down, Button::Down),
    (Scancode::Left, Button::Left),
    (Scancode::S, Button::Triangle),
    (Scancode::C, Button::Circle),
    (Scancode::X, Button::Cross),
    (Scancode::Z, Button::Square),
    (Scancode::Q, Button::L),
    (Scancode::W, Button::R),
    (Scancode::Return, Button::Start),
    (Scancode::Backspace, Button::Select),
    (Scancode::Home, Button::Home),
    (Scancode::PageUp, Button::VolumeUp),
    (Scancode::PageDown, Button::VolumeDown),
    (Scancode::D, Button::Display),
    (Scancode::M, Button::Sound),
];

/// The names of SDL give the position of a button, not its label.
pub const PAD: [(PadButton, Button); 13] = [
    (PadButton::DPadUp, Button::Up),
    (PadButton::DPadRight, Button::Right),
    (PadButton::DPadDown, Button::Down),
    (PadButton::DPadLeft, Button::Left),
    (PadButton::North, Button::Triangle),
    (PadButton::East, Button::Circle),
    (PadButton::South, Button::Cross),
    (PadButton::West, Button::Square),
    (PadButton::LeftShoulder, Button::L),
    (PadButton::RightShoulder, Button::R),
    (PadButton::Start, Button::Start),
    (PadButton::Back, Button::Select),
    (PadButton::Guide, Button::Home),
];

/// The buttons between two frames.
#[derive(Default)]
pub struct Input;

impl Input {
    pub fn handle(&mut self, _event: &Event) {}

    /// The buttons for the next frame.
    pub fn take(&mut self) -> Buttons {
        Buttons::default()
    }
}
