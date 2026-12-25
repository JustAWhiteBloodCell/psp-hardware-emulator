//! The loop of a run: what the program does between two frames.

use crate::{
    boot,
    host::Host,
    menu::{Item, Status},
    power_notice::PowerNotice,
    presses::Presses,
    series::Series,
    slot::Slots,
    states::States,
};
use psp_core::{
    buttons::{Buttons, Stick},
    machine::Machine,
};
use std::{
    error::Error,
    ops::{ControlFlow, Range},
};

/// 525 x 286 pixels at 9 MHz, with a CPU of 222 MHz. See docs/hardware/display.md.
pub const STEPS_PER_FRAME: u64 = 3_703_700;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Session<'a> {
    pub states: &'a States<'a>,
    pub presses: &'a Presses,
    pub slots: Slots,
    pub series: Option<Series>,
    pub host: Host,
    pub power_notice: PowerNotice,
}

impl Session<'_> {
    /// Tells where the CPU is after the last step. A stop is an error.
    pub fn run(&mut self, machine: &mut Machine, steps: Range<u64>) -> Result<String> {
        self.start(machine, steps.start);
        let states = self.states;
        let next_pause = |step| {
            let end = frame(step).saturating_mul(STEPS_PER_FRAME);
            states.next_after(step).map_or(end, |save| save.min(end))
        };
        let last_step = steps.end;
        boot::run(machine, steps, next_pause, |machine, step| {
            states.save(machine, step)?;
            if !step.is_multiple_of(STEPS_PER_FRAME) && step != last_step {
                return Ok(ControlFlow::Continue(()));
            }
            self.end_frame(machine, step)
        })
    }

    /// A state has the input of the run before.
    fn start(&mut self, machine: &mut Machine, step: u64) {
        machine.set_stick(Stick::default());
        machine.set_buttons(self.presses.join(frame(step), Buttons::default()));
        self.slots.start_frame(machine, frame(step));
    }

    /// Also prepares the next frame.
    fn end_frame(&mut self, machine: &mut Machine, step: u64) -> Result<ControlFlow<()>> {
        if let Some(series) = &mut self.series {
            series.end_frame(|| Ok(machine.picture()?))?;
        }
        let status = Status {
            stick: self.slots.stick.place(),
            disc: self.slots.disc.place(),
            is_running: true,
            has_state_file: false,
        };
        let wishes = self.host.end_frame(machine, status)?;
        self.power_notice.examine(machine.power());
        machine.set_buttons(self.presses.join(frame(step), wishes.buttons));
        self.power_notice.examine(machine.power());
        match wishes.item {
            Some(Item::Stick) => self.slots.stick.change(machine),
            Some(Item::Disc) => self.slots.disc.change(machine),
            // The window does these items itself.
            Some(Item::Save | Item::Load | Item::Power | Item::End) | None => {}
        }
        self.slots.start_frame(machine, frame(step));
        Ok(wishes.flow)
    }

    /// The window stays open until the user closes it.
    pub fn end(&mut self, machine: &Machine) -> Result<()> {
        if let Some(series) = &self.series {
            println!("{series}");
        }
        if let Host::Window(window, speaker) = &mut self.host {
            speaker.show_warning();
            window.hold(machine.picture()?.as_deref())?;
        }
        Ok(())
    }
}

/// The number of the frame after this step. The first frame of the machine has the number 1.
pub fn frame(step: u64) -> u64 {
    step / STEPS_PER_FRAME + 1
}
