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

/// The part of a host that a run uses. The window can be in a different thread.
pub trait Connection {
    fn has_window(&self) -> bool;

    /// Shows the short text on the menu bar, if there is one.
    fn show_message(&mut self, text: &str);

    /// Tells on the menu bar that a save succeeded.
    fn show_saved(&mut self);

    /// Shows the frame and gives the wishes of the user for the next one.
    fn end_frame(
        &mut self,
        machine: &mut Machine,
        status: Status,
    ) -> Result<Wishes, Box<dyn Error>>;

    /// Shows the last picture after the run, until the user closes the window.
    fn hold(&mut self, machine: &Machine) -> Result<(), Box<dyn Error>>;
}

impl Host {
    pub fn with_window(window: Window) -> Self {
        Self::Window(Box::new(window), Speaker::default())
    }

    pub fn without_window() -> Result<Self, Box<dyn Error>> {
        Ok(Self::Signals(sdl3::init()?.event_pump()?))
    }
}

impl Connection for Host {
    fn has_window(&self) -> bool {
        matches!(self, Self::Window(..))
    }

    fn show_message(&mut self, text: &str) {
        if let Self::Window(window, _) = self {
            window.show_message(text);
        }
    }

    fn show_saved(&mut self) {
        if let Self::Window(window, _) = self {
            window.show_saved();
        }
    }

    fn end_frame(
        &mut self,
        machine: &mut Machine,
        status: Status,
    ) -> Result<Wishes, Box<dyn Error>> {
        match self {
            Self::Window(window, speaker) => {
                let volume = Volume::new(machine.sound_levels());
                speaker.play(&machine.take_sound(), volume);
                window.show_status(status);
                let flow = window.show_machine(machine)?;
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

    fn hold(&mut self, machine: &Machine) -> Result<(), Box<dyn Error>> {
        if let Self::Window(window, speaker) = self {
            speaker.show_warning();
            window.hold(machine.picture()?.as_deref())?;
        }
        Ok(())
    }
}

pub fn read_signals(events: &mut EventPump) -> ControlFlow<()> {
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
