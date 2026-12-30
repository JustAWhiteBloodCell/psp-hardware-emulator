//! Compares the two types of window on the display of the user. See docs/speed.md#your-display

use super::{Request, Result};
use crate::{
    boot,
    frame_times::{FrameTimes, Table},
    graphics,
    host::{Connection, Host},
    menu::Status,
    session::STEPS_PER_FRAME,
    slot::Slots,
    window::Window,
};
use psp_core::machine::Machine;
use std::ops::ControlFlow;

/// The parts of a measurement, in frames.
pub struct Frames {
    /// The start of the firmware, without a window.
    pub start: u64,
    /// The first frames of each window, which are not in the result.
    pub skipped: u64,
    pub measured: u64,
}

impl Frames {
    /// The menu of 1.50 comes at frame 1500 or earlier. Each window stays for 21 seconds.
    pub const MENU: Self = Self {
        start: 2400,
        skipped: 60,
        measured: 1200,
    };
}

impl Request<'_> {
    /// The run reads the files of the console, but it never writes them.
    pub fn measure_windows(&self, frames: &Frames) -> Result<Table> {
        let engine = graphics::engine_with_renderer(&self.graphics)?;
        let mut machine = self.new_machine(engine)?;
        // The program writes the files only through `NextRun`, and nothing here uses it.
        let (_, stick) = self
            .next_run
            .continue_last_run(self.files[1], &mut machine)?;
        let mut slots = Slots {
            stick,
            disc: self.disc.slot()?,
        };
        slots.start_frame(&mut machine, 1);
        let mut run = Run { machine, step: 0 };
        run.show(frames.start, &mut Host::without_window()?, |_| ())?;
        // The first window must not play the sound of the start.
        drop(run.machine.take_sound());
        let window = Window::open_on(&self.graphics.gpu)?;
        if !window.uses_gpu() {
            return Err("SDL_GPU cannot draw a window here, so there is no comparison".into());
        }
        let gpu = run.measure("SDL_GPU", window, frames)?;
        let sdl = run.measure("SDL renderer", Window::open()?, frames)?;
        Ok(Table(vec![sdl, gpu]))
    }
}

/// All windows show the same machine.
struct Run {
    machine: Machine,
    step: u64,
}

impl Run {
    fn measure(
        &mut self,
        name: &'static str,
        window: Window,
        frames: &Frames,
    ) -> Result<FrameTimes> {
        let mut host = Host::with_window(window);
        let mut times = FrameTimes::new(name);
        self.show(frames.skipped, &mut host, |_| ())?;
        self.show(frames.measured, &mut host, |host| {
            if let Host::Window(window, _) = host {
                times.add(window.last_frame());
            }
        })?;
        Ok(times)
    }

    fn show(&mut self, frames: u64, host: &mut Host, mut note: impl FnMut(&Host)) -> Result<()> {
        let end = self.step + frames * STEPS_PER_FRAME;
        let next_pause = |step| step + STEPS_PER_FRAME;
        boot::run(
            &mut self.machine,
            self.step..end,
            next_pause,
            |machine, _| {
                if host.end_frame(machine, Status::default())?.flow.is_break() {
                    return Err("the user stopped the measurement, so there is no result".into());
                }
                note(host);
                Ok(ControlFlow::Continue(()))
            },
        )?;
        self.step = end;
        Ok(())
    }
}
