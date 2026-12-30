//! Changes the keys and the controller of the user into the buttons of the PSP.

use psp_core::buttons::{Button, Buttons, Stick};
use sdl3::{
    event::{Event, WindowEvent},
    gamepad::{Axis, Button as PadButton},
    keyboard::Scancode,
    mouse::MouseButton,
};

/// The keys are positions on a US keyboard, so a different layout does not move them.
pub const KEYS: [(Scancode, Button); 18] = [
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
    (Scancode::P, Button::Power),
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Key(Scancode),
    Pad(PadButton),
    /// The left button, on the menu bar.
    Mouse,
}

/// The buttons between two frames.
#[derive(Default)]
pub struct Input {
    held: Vec<(Source, Button)>,
    /// The new presses of this frame. The user possibly released them already.
    pressed: Buttons,
    stick: Stick,
}

impl Input {
    pub fn handle(&mut self, event: &Event) {
        if let Some((source, is_down)) = change(event) {
            self.held.retain(|&(held, _)| held != source);
            if let (true, Some(button)) = (is_down, button(source)) {
                self.hold(source, button);
            }
        } else if let Event::GamepadAxisMotion { axis, value, .. } = event {
            self.move_stick(*axis, *value);
        } else if let Event::GamepadRemoved { .. } = event {
            self.stick = Stick::default();
            self.held
                .retain(|(source, _)| !matches!(source, Source::Pad(_)));
        }
    }

    /// The button is down until the user releases the source.
    pub(crate) fn hold(&mut self, source: Source, button: Button) {
        self.held.push((source, button));
        self.pressed = self.pressed.with(button);
    }

    /// Releases all keys, also the new presses. The controller does not change.
    pub fn release_keys(&mut self) {
        self.held
            .retain(|(source, _)| !matches!(source, Source::Key(_)));
        self.pressed = self.held();
    }

    /// The left stick of the controller has the same directions as the stick of the PSP.
    fn move_stick(&mut self, axis: Axis, value: i16) {
        let position = ((i32::from(value) + 0x8000) >> 8) as u8;
        if axis == Axis::LeftX {
            self.stick.x = position;
        } else if axis == Axis::LeftY {
            self.stick.y = position;
        }
    }

    /// The position of the stick now.
    pub fn stick(&self) -> Stick {
        self.stick
    }

    /// The buttons that are down now, without the new presses that the user already released.
    pub fn held(&self) -> Buttons {
        self.held.iter().map(|&(_, button)| button).collect()
    }

    /// The buttons for the next frame.
    pub fn take(&mut self) -> Buttons {
        self.take_presses().with_all(self.held())
    }

    /// Only the new presses. A button that stays down is not one of them.
    pub fn take_presses(&mut self) -> Buttons {
        std::mem::take(&mut self.pressed)
    }
}

/// The key or the button of an event, and if the user presses it. A key that stays down sends
/// more events, and they are not a press.
fn change(event: &Event) -> Option<(Source, bool)> {
    if let Event::KeyDown { repeat: true, .. } = event {
        None
    } else if let Event::KeyDown { scancode, .. } = event {
        scancode.map(|key| (Source::Key(key), true))
    } else if let Event::KeyUp { scancode, .. } = event {
        scancode.map(|key| (Source::Key(key), false))
    } else if let Event::GamepadButtonDown { button, .. } = event {
        Some((Source::Pad(*button), true))
    } else if let Event::GamepadButtonUp { button, .. } = event {
        Some((Source::Pad(*button), false))
    } else if let Event::MouseButtonUp {
        mouse_btn: MouseButton::Left,
        ..
    } = event
    {
        Some((Source::Mouse, false))
    } else if let Event::Window {
        win_event: WindowEvent::FocusLost,
        ..
    } = event
    {
        // SDL possibly sends no release of the mouse after this.
        Some((Source::Mouse, false))
    } else {
        None
    }
}

fn button(source: Source) -> Option<Button> {
    match source {
        Source::Key(key) => find(&KEYS, key),
        Source::Pad(button) => find(&PAD, button),
        Source::Mouse => None,
    }
}

fn find<T: Copy + PartialEq>(table: &[(T, Button)], wanted: T) -> Option<Button> {
    table
        .iter()
        .find_map(|&(source, button)| (source == wanted).then_some(button))
}
