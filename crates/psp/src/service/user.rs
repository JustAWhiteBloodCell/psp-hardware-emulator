//! What the user did since the last frame. The main thread writes it, and the emulator reads it at the
//! end of its frame. See docs/design.md#threads-of-the-program

use crate::{
    host::Wishes,
    input,
    long_wait::{self, Progress},
    menu::Item,
};
use psp_core::buttons::{Buttons, Stick};
use std::{
    mem,
    ops::ControlFlow,
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
};

#[derive(Default)]
pub struct User {
    state: Mutex<State>,
    /// The emulator waits for this.
    changed: Condvar,
}

#[derive(Default)]
struct State {
    input: Input,
    /// The new presses that the emulator did not get yet.
    pressed: Buttons,
    item: Option<Item>,
    shown: u64,
    wants_end: bool,
    /// The main thread cannot continue.
    error: Option<String>,
}

/// The buttons and the stick at one time.
#[derive(Clone, Copy, Default)]
pub struct Input {
    /// The user possibly released them already.
    pub pressed: Buttons,
    pub held: Buttons,
    pub stick: Stick,
}

impl Input {
    /// The new presses since the last call, and what is down now.
    pub fn take(from: &mut input::Input) -> Self {
        Self {
            pressed: from.take_presses(),
            held: from.held(),
            stick: from.stick(),
        }
    }
}

impl User {
    /// The emulator can be slow, so this keeps each new press.
    pub fn add_input(&self, input: Input, item: Option<Item>) {
        let mut state = self.lock();
        state.pressed = state.pressed.with_all(input.pressed);
        state.input = input;
        state.item = item.or(state.item);
    }

    /// The run ends after the present frame.
    pub fn end(&self) {
        self.change(|state| state.wants_end = true);
    }

    pub fn stop(&self, error: String) {
        self.change(|state| {
            state.error.get_or_insert(error);
        });
    }

    pub fn add_shown_frame(&self) {
        self.change(|state| state.shown += 1);
    }

    /// Waits until the main thread did all these frames, or until the run must end.
    pub fn wait_for(&self, frames: u64, progress: &Progress) {
        let is_late =
            |state: &mut State| state.shown < frames && !state.wants_end && state.error.is_none();
        drop(long_wait::wait_while(
            &self.changed,
            self.lock(),
            is_late,
            progress,
        ));
    }

    /// The input for the next frame. A button that is down stays down.
    pub fn take_wishes(&self) -> Result<Wishes, String> {
        let mut state = self.lock();
        state.examine()?;
        Ok(Wishes {
            flow: if state.wants_end {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            },
            buttons: mem::take(&mut state.pressed).with_all(state.input.held),
            stick: state.input.stick,
            item: state.item.take(),
        })
    }

    /// After the last frame, nothing takes the wishes, but an error can still come.
    pub fn examine(&self) -> Result<(), String> {
        self.lock().examine()
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    /// Gives an error one time. The run cannot continue after it.
    fn examine(&mut self) -> Result<(), String> {
        let Some(error) = self.error.take() else {
            return Ok(());
        };
        self.wants_end = true;
        Err(error)
    }
}
