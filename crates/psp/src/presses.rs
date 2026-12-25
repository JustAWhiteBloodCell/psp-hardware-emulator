//! Presses buttons in frames that the user gives on the command line.

use psp_core::buttons::{Button, Buttons};
use std::{num::NonZeroU64, ops::RangeInclusive};

type Result<T> = std::result::Result<T, String>;

const NAMES: [(&str, Button); 18] = [
    ("up", Button::Up),
    ("right", Button::Right),
    ("down", Button::Down),
    ("left", Button::Left),
    ("triangle", Button::Triangle),
    ("circle", Button::Circle),
    ("cross", Button::Cross),
    ("square", Button::Square),
    ("select", Button::Select),
    ("start", Button::Start),
    ("l", Button::L),
    ("r", Button::R),
    ("home", Button::Home),
    ("volume-up", Button::VolumeUp),
    ("volume-down", Button::VolumeDown),
    ("display", Button::Display),
    ("sound", Button::Sound),
    ("power", Button::Power),
];

/// Each button with its frames. The first frame of a run has the number 1.
#[derive(Default)]
pub struct Presses(Vec<(Button, RangeInclusive<u64>)>);

impl Presses {
    pub fn add(&mut self, button: &str, first: &str, last: &str) -> Result<()> {
        let frames = frames(first, last)?;
        self.0.push((find(button)?, frames));
        Ok(())
    }

    /// The buttons of this frame, together with the buttons of the window.
    pub fn join(&self, frame: u64, buttons: Buttons) -> Buttons {
        self.0
            .iter()
            .filter(|(_, frames)| frames.contains(&frame))
            .fold(buttons, |buttons, &(button, _)| buttons.with(button))
    }
}

/// The first frame of a run has the number 1.
pub(crate) fn frames(first: &str, last: &str) -> Result<RangeInclusive<u64>> {
    let first = frame("FIRST", first)?;
    let last = frame("LAST", last)?;
    if last < first {
        return Err(format!("LAST is {last}, but FIRST is {first}"));
    }
    Ok(first..=last)
}

pub(crate) fn frame(name: &str, text: &str) -> Result<u64> {
    text.parse()
        .map(NonZeroU64::get)
        .map_err(|error| format!("{name} is {text}: {error}"))
}

fn find(wanted: &str) -> Result<Button> {
    let button = NAMES.iter().find(|(name, _)| *name == wanted);
    button.map(|&(_, button)| button).ok_or_else(|| {
        let names = NAMES.map(|(name, _)| name).join(", ");
        format!("unknown button {wanted}. The buttons are {names}")
    })
}
