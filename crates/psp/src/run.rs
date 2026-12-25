//! Runs the machine and shows what it did.

use crate::{
    boot, disc_options, graphics,
    host::Host,
    menu::{Item, Status},
    next_run,
    power_notice::PowerNotice,
    ppm,
    presses::Presses,
    series::Series,
    slot::Removals,
    states::{self, States},
};
use psp_core::{
    buttons::{Buttons, Stick},
    graphics_engine::Stalls,
    machine::Machine,
    screen::{HEIGHT, WIDTH},
};
use std::{
    error::Error,
    fs,
    io::{self, Write},
    num::NonZeroU64,
    ops::ControlFlow,
    process::ExitCode,
    slice::Iter,
};

/// 525 x 286 pixels at 9 MHz, with a CPU of 222 MHz. See docs/hardware/display.md.
const STEPS_PER_FRAME: u64 = 3_703_700;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The arguments after `--boot`.
pub struct Request<'a> {
    files: [&'a str; 3],
    steps: u64,
    picture: Option<&'a str>,
    /// The folder and the number of frames for each picture.
    pictures: Option<(&'a str, NonZeroU64)>,
    next_run: next_run::Options<'a>,
    states: states::Options<'a>,
    presses: Presses,
    disc: disc_options::Options<'a>,
    has_window: bool,
    accepts_each_certificate: bool,
    has_busy_video_unit: bool,
    stalls: Stalls,
}

impl<'a> Request<'a> {
    /// `files` are the boot ROM, the NAND and the keys.
    pub fn new(files: [&'a str; 3], steps: &str, options: &[&'a str]) -> Result<Self> {
        let steps = steps
            .parse()
            .map_err(|error| format!("STEPS is {steps}: {error}"))?;
        let mut request = Self {
            files,
            steps,
            picture: None,
            pictures: None,
            next_run: next_run::Options::default(),
            states: states::Options::default(),
            presses: Presses::default(),
            disc: disc_options::Options::default(),
            has_window: false,
            accepts_each_certificate: false,
            has_busy_video_unit: false,
            stalls: Stalls::default(),
        };
        let mut options = options.iter();
        while let Some(&option) = options.next() {
            request.add_option(option, &mut options)?;
        }
        request.next_run.examine()?;
        request.disc.examine()?;
        Ok(request)
    }

    /// Takes the values of the option from `values`.
    fn add_option(&mut self, option: &str, values: &mut Iter<'_, &'a str>) -> Result<()> {
        match option {
            "--picture" => {
                let file = values.next().ok_or("--picture needs a file")?;
                self.picture = Some(file);
            }
            "--pictures" => {
                let (Some(folder), Some(frames)) = (values.next(), values.next()) else {
                    return Err("--pictures needs a folder and a number of frames".into());
                };
                let interval = frames
                    .parse()
                    .map_err(|error| format!("FRAMES is {frames}: {error}"))?;
                self.pictures = Some((folder, interval));
            }
            "--nand-changes" => {
                let file = values.next().ok_or("--nand-changes needs a file")?;
                self.next_run.nand_changes = Some(file);
            }
            "--syscon-state" => {
                let file = values.next().ok_or("--syscon-state needs a file")?;
                self.next_run.syscon_state = Some(file);
            }
            "--memory-stick" => {
                let file = values.next().ok_or("--memory-stick needs a file")?;
                self.next_run.memory_stick = Some(file);
            }
            "--memory-stick-changes" => {
                let file = values.next().ok_or("--memory-stick-changes needs a file")?;
                self.next_run.memory_stick_changes = Some(file);
            }
            "--remove-memory-stick" => add_removal(&mut self.next_run.removals, option, values)?,
            "--remove-disc" => add_removal(&mut self.disc.removals, option, values)?,
            "--save-state" => {
                let (Some(file), Some(step)) = (values.next(), values.next()) else {
                    return Err("--save-state needs a file and a step".into());
                };
                self.states.add_save(file, step)?;
            }
            "--load-state" => {
                let file = values.next().ok_or("--load-state needs a file")?;
                self.states.set_load(file);
            }
            "--press" => {
                let (Some(button), Some(first), Some(last)) =
                    (values.next(), values.next(), values.next())
                else {
                    return Err("--press needs a button, a first frame and a last frame".into());
                };
                self.presses.add(button, first, last)?;
            }
            "--disc" => {
                let file = values.next().ok_or("--disc needs a file")?;
                self.disc.file = Some(file);
            }
            "--add-closed-time" => self.next_run.adds_closed_time = true,
            "--disc-region" => {
                let code = values.next().ok_or("--disc-region needs a code")?;
                self.disc.add_region_code(code)?;
            }
            "--refuse-disc" => self.disc.refuses = true,
            "--video-never-ready" => self.has_busy_video_unit = true,
            "--accept-certificates" => self.accepts_each_certificate = true,
            "--window" => self.has_window = true,
            "--fast-stalls" => self.stalls = Stalls::Fast,
            _ => return Err(format!("unknown option of --boot: {option}").into()),
        }
        Ok(())
    }

    /// Shows each error of the run itself, because the window can stay open after it.
    pub fn run(&self) -> Result<ExitCode> {
        let states = States::new(&self.states, self.files[0], self.files[1])?;
        if self.states.has_load() {
            self.next_run.examine_with_state()?;
        }
        let mut machine = boot::load(
            self.files,
            self.accepts_each_certificate,
            graphics::engine(self.stalls),
        )?;
        let mut next_run = self
            .next_run
            .continue_last_run(self.files[1], &mut machine)?;
        if self.disc.refuses {
            machine.refuse_discs();
        }
        if self.has_busy_video_unit {
            machine.keep_video_unit_busy();
        }
        let mut disc_slot = self.disc.slot()?;
        // The state is from the end of a frame, before the slots started the next one.
        let last_frame = frame(states.first_step()?.saturating_sub(1));
        next_run.stick_slot.start_frame(&mut machine, last_frame);
        disc_slot.start_frame(&mut machine, last_frame);
        let (mut machine, first) = states.load(machine)?;
        let steps = first..self.steps;
        states.examine_steps(&steps)?;
        let mut host = Host::open(self.has_window)?;
        let mut series = self.pictures.map(|(folder, interval)| {
            Series::new(folder.into(), interval).after(first / STEPS_PER_FRAME)
        });
        // The state has the input of the run before.
        machine.set_stick(Stick::default());
        machine.set_buttons(self.presses.join(frame(first), Buttons::default()));
        next_run.stick_slot.start_frame(&mut machine, frame(first));
        disc_slot.start_frame(&mut machine, frame(first));
        let next_pause = |step| {
            let end = frame(step).saturating_mul(STEPS_PER_FRAME);
            states.next_after(step).map_or(end, |save| save.min(end))
        };
        let mut power_notice = PowerNotice::default();
        let result = boot::run(&mut machine, steps, next_pause, |machine, step| {
            states.save(machine, step)?;
            if !step.is_multiple_of(STEPS_PER_FRAME) && step != self.steps {
                return Ok(ControlFlow::Continue(()));
            }
            if let Some(series) = &mut series {
                series.end_frame(|| Ok(machine.picture()?))?;
            }
            let stick_slot = &mut next_run.stick_slot;
            let status = Status {
                stick: stick_slot.place(),
                disc: disc_slot.place(),
                is_running: true,
            };
            let wishes = host.end_frame(machine, status)?;
            power_notice.examine(machine.power());
            machine.set_buttons(self.presses.join(frame(step), wishes.buttons));
            power_notice.examine(machine.power());
            match wishes.item {
                Some(Item::Stick) => stick_slot.change(machine),
                Some(Item::Disc) => disc_slot.change(machine),
                // The window does these items itself.
                Some(Item::Power | Item::End) | None => {}
            }
            stick_slot.start_frame(machine, frame(step));
            disc_slot.start_frame(machine, frame(step));
            Ok(wishes.flow)
        });
        // Do this first, because the report can fail and the window can stay open.
        let kept = next_run.save(&mut machine);
        let code = self.report(&mut machine, result, kept)?;
        if let Some(series) = &series {
            println!("{series}");
        }
        if let Host::Window(window) = &mut host {
            window.hold(machine.picture()?.as_deref())?;
        }
        Ok(code)
    }

    fn report(
        &self,
        machine: &mut Machine,
        result: Result<String>,
        kept: Vec<Result<()>>,
    ) -> Result<ExitCode> {
        show_debug_text(&machine.take_debug_text())?;
        for warning in machine.warnings() {
            eprintln!("warning: {warning}");
        }
        let saved = match self.picture {
            Some(file) => save_picture(machine, file),
            None => Ok(()),
        };
        let mut code = ExitCode::SUCCESS;
        let result = result.map(|text| println!("{text}"));
        for part in [result, saved].into_iter().chain(kept) {
            if let Err(error) = part {
                eprintln!("{error}");
                code = ExitCode::FAILURE;
            }
        }
        Ok(code)
    }
}

fn add_removal(removals: &mut Removals, option: &str, values: &mut Iter<'_, &str>) -> Result<()> {
    let (Some(first), Some(last)) = (values.next(), values.next()) else {
        return Err(format!("{option} needs a first frame and a last frame").into());
    };
    Ok(removals.add(first, last)?)
}

/// The number of the frame after this step. The first frame of the machine has the number 1.
fn frame(step: u64) -> u64 {
    step / STEPS_PER_FRAME + 1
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

fn save_picture(machine: &Machine, file: &str) -> Result<()> {
    let rgb = machine
        .picture()?
        .ok_or_else(|| format!("{file}: there is no picture, because the scanout is off"))?;
    fs::write(file, ppm::encode(&rgb, WIDTH, HEIGHT))
        .map_err(|error| format!("{file}: {error}"))?;
    Ok(())
}
