//! The connection between a run and the user: a window, or only the signals.

use crate::{
    menu::{Item, Status},
    sound::Speaker,
    volume::Volume,
    window::Window,
};
use psp_core::{
    buttons::{Buttons, Stick},
    machine::Machine,
};
use sdl3::{EventPump, event::Event};
use std::{error::Error, ops::ControlFlow};

pub enum Host {
    Window(Box<Window>, Speaker),
    /// SDL catches SIGINT and SIGTERM and changes them into an event, so a run without a
    /// window must also read the events. See docs/design.md#interfaces
    Signals(EventPump),
}

/// What the user did in a frame.
pub struct Wishes {
    pub flow: ControlFlow<()>,
    pub buttons: Buttons,
    pub stick: Stick,
    pub item: Option<Item>,
}

impl Host {
    pub fn open(has_window: bool) -> Result<Self, Box<dyn Error>> {
        Ok(if has_window {
            Self::Window(Box::new(Window::open()?), Speaker::default())
        } else {
            Self::Signals(sdl3::init()?.event_pump()?)
        })
    }

    pub fn has_window(&self) -> bool {
        matches!(self, Self::Window(..))
    }

    /// Shows the short text on the menu bar, if there is one.
    pub fn show_message(&mut self, text: &str) {
        if let Self::Window(window, _) = self {
            window.show_message(text);
        }
    }

    /// Tells on the menu bar that a save succeeded.
    pub fn show_saved(&mut self) {
        if let Self::Window(window, _) = self {
            window.show_saved();
        }
    }

    /// Shows the frame and gives the wishes of the user for the next one.
    pub fn end_frame(
        &mut self,
        machine: &mut Machine,
        status: Status,
    ) -> Result<Wishes, Box<dyn Error>> {
        match self {
            Self::Window(window, speaker) => {
                let volume = Volume::new(machine.sound_levels());
                speaker.play(&machine.take_sound(), volume);
                window.show_status(status);
                let flow = window.show(machine.picture()?.as_deref())?;
                Ok(Wishes {
                    flow,
                    buttons: window.take_buttons(),
                    stick: window.stick(),
                    item: window.take_item(),
                })
            }
            Self::Signals(events) => Ok(Wishes {
                flow: read_signals(events),
                buttons: Buttons::default(),
                stick: Stick::default(),
                item: None,
            }),
        }
    }
}

fn read_signals(events: &mut EventPump) -> ControlFlow<()> {
    // Read all events, so that the queue of SDL does not become full.
    let quits = events
        .poll_iter()
        .filter(|event| matches!(event, Event::Quit { .. }));
    if quits.count() == 0 {
        ControlFlow::Continue(())
    } else {
        ControlFlow::Break(())
    }
}
