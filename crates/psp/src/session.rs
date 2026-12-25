//! The loop of a run: what the program does between two frames.

use crate::{
    boot,
    draw_watch::DrawWatch,
    host::Host,
    menu::{Item, Status},
    menu_state::MenuState,
    next_run::{NextRun, SaveError},
    power_notice::PowerNotice,
    presses::Presses,
    series::Series,
    slot::Slots,
    states::States,
    stick_moves::StickMoves,
};
use psp_core::{
    buttons::{Buttons, Stick},
    machine::Machine,
};
use std::{
    error::Error,
    io::{self, Write},
    ops::{ControlFlow, Range},
    rc::Rc,
};

/// 525 x 286 pixels at 9 MHz, with a CPU of 222 MHz. See docs/hardware/display.md.
pub const STEPS_PER_FRAME: u64 = 3_703_700;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Session<'a> {
    pub states: &'a States<'a>,
    pub presses: &'a Presses,
    pub stick_moves: &'a StickMoves,
    pub slots: Slots,
    pub series: Option<Series>,
    pub host: Host,
    pub power_notice: PowerNotice,
    pub menu_state: Option<MenuState>,
    pub next_run: NextRun,
    pub watches: &'a [Rc<dyn DrawWatch>],
    /// Makes a machine with the options of the run and with no media.
    pub new_machine: &'a dyn Fn() -> Result<Machine>,
    /// The step of the state that the user loaded in this frame.
    pub loaded_step: Option<u64>,
}

impl Session<'_> {
    /// Tells where the CPU is after the last step. A stop is an error.
    pub fn run(&mut self, machine: &mut Machine, steps: Range<u64>) -> Result<String> {
        let Range { mut start, end } = steps;
        loop {
            let text = self.run_until_load(machine, start..end)?;
            let Some(step) = self.loaded_step.take() else {
                return Ok(text);
            };
            start = step;
        }
    }

    fn run_until_load(&mut self, machine: &mut Machine, steps: Range<u64>) -> Result<String> {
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
            let flow = self.end_frame(machine, step)?;
            if step != last_step {
                self.start_watches(step);
            }
            Ok(flow)
        })
    }

    /// A state has the input of the run before.
    fn start(&mut self, machine: &mut Machine, step: u64) {
        machine.set_stick(self.stick_moves.choose(frame(step), Stick::default()));
        machine.set_buttons(self.presses.join(frame(step), Buttons::default()));
        self.slots.start_frame(machine, frame(step));
        self.start_watches(step);
    }

    fn start_watches(&self, step: u64) {
        for watch in self.watches {
            watch.start_frame(frame(step));
        }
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
            has_state_file: self.menu_state.is_some(),
        };
        let wishes = self.host.end_frame(machine, status)?;
        self.power_notice.examine(machine.power());
        machine.set_stick(self.stick_moves.choose(frame(step), wishes.stick));
        machine.set_buttons(self.presses.join(frame(step), wishes.buttons));
        self.power_notice.examine(machine.power());
        self.keep_files(machine);
        match wishes.item {
            Some(Item::Stick) => self.slots.stick.change(machine),
            Some(Item::Disc) => self.slots.disc.change(machine),
            Some(Item::Save) => self.save(machine, step),
            Some(Item::Load) => {
                self.load(machine)?;
                if self.loaded_step.is_some() {
                    return Ok(ControlFlow::Break(()));
                }
            }
            // The window does these items itself.
            Some(Item::Power | Item::End) | None => {}
        }
        self.slots.start_frame(machine, frame(step));
        Ok(wishes.flow)
    }

    /// The computer of a user can stop before the end of the run.
    fn keep_files(&mut self, machine: &mut Machine) {
        if !self.host.has_window() {
            return;
        }
        for SaveError { data, error } in self.next_run.end_frame(machine) {
            eprintln!("the data of the {data} is not saved: {error}");
            let text = format!("the data of the {data} is not saved");
            self.host.show_message(&text);
        }
    }

    fn save(&mut self, machine: &mut Machine, step: u64) {
        let Some(state) = &mut self.menu_state else {
            return;
        };
        match state.save(machine, step, &self.slots) {
            Ok(()) => self.host.show_saved(),
            Err(error) => show_error(&mut self.host, state, "no save", &error.to_string()),
        }
    }

    /// After an error of the load, the machine continues.
    fn load(&mut self, machine: &mut Machine) -> Result<()> {
        let Some(state) = &self.menu_state else {
            return Ok(());
        };
        match state.replace(machine, &mut self.slots, self.new_machine) {
            Ok((mut old, step)) => {
                show_texts(&mut old)?;
                if let Some(series) = &mut self.series {
                    series.go_to(step / STEPS_PER_FRAME);
                }
                self.power_notice.examine(machine.power());
                self.loaded_step = Some(step);
                self.next_run.replace_machine();
            }
            Err(error) => show_error(&mut self.host, state, "no load", &error.to_string()),
        }
        Ok(())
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

/// The terminal has space for the complete text.
fn show_error(host: &mut Host, state: &MenuState, what: &str, error: &str) {
    eprintln!("{what}: {error}");
    host.show_message(&format!("{what}: {}", state.reason(error)));
}

/// The debug text and the warnings of a machine that does no more steps.
pub fn show_texts(machine: &mut Machine) -> io::Result<()> {
    show_debug_text(&machine.take_debug_text())?;
    for warning in machine.warnings() {
        eprintln!("warning: {warning}");
    }
    Ok(())
}

/// The text helps most after a stop, so show it before the reason.
fn show_debug_text(text: &[u8]) -> io::Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    let mut output = io::stdout();
    output.write_all(text)?;
    writeln!(output)
}
