//! The connection between a run and the user: a window, or only the signals.

use crate::window::Window;
use psp_core::{buttons::Buttons, machine::Machine};
use sdl3::{EventPump, event::Event};
use std::{error::Error, ops::ControlFlow};

pub enum Host {
    Window(Window),
    /// SDL catches SIGINT and SIGTERM and changes them into an event, so a run without a
    /// window must also read the events. See docs/design.md#interfaces
    Signals(EventPump),
}

impl Host {
    pub fn open(has_window: bool) -> Result<Self, Box<dyn Error>> {
        Ok(if has_window {
            Self::Window(Window::open()?)
        } else {
            Self::Signals(sdl3::init()?.event_pump()?)
        })
    }

    /// Shows the frame and gives the buttons for the next one. The user can end the run.
    pub fn end_frame(
        &mut self,
        machine: &mut Machine,
    ) -> Result<(ControlFlow<()>, Buttons), Box<dyn Error>> {
        match self {
            Self::Window(window) => {
                let flow = window.show(machine.picture()?.as_deref())?;
                machine.set_stick(window.stick());
                Ok((flow, window.take_buttons()))
            }
            Self::Signals(events) => Ok((read_signals(events), Buttons::default())),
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
