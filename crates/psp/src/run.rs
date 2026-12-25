//! Runs the machine and shows what it did.

use crate::{
    boot, graphics,
    host::Host,
    iso_file::IsoFile,
    nand_changes::NandChanges,
    ppm,
    presses::Presses,
    series::Series,
    states::{self, States},
    syscon_state::{LastRun, SysconState},
};
use psp_core::{
    buttons::{Buttons, Stick},
    graphics_engine::Stalls,
    machine::Machine,
    screen::{HEIGHT, WIDTH},
    syscon::KeptState,
};
use std::{
    error::Error,
    fs,
    io::{self, Write},
    num::NonZeroU64,
    ops::ControlFlow,
    process::ExitCode,
    slice::Iter,
    time::SystemTime,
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
    /// The file that keeps the changes to the NAND.
    nand_changes: Option<&'a str>,
    /// The file that keeps the clock and the memory of syscon.
    syscon_state: Option<&'a str>,
    adds_closed_time: bool,
    states: states::Options<'a>,
    presses: Presses,
    disc: Option<&'a str>,
    /// The disc has all codes of a game if this is empty.
    region_codes: Vec<u32>,
    refuses_disc: bool,
    has_window: bool,
    accepts_each_certificate: bool,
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
            nand_changes: None,
            syscon_state: None,
            adds_closed_time: false,
            states: states::Options::default(),
            presses: Presses::default(),
            disc: None,
            region_codes: Vec::new(),
            refuses_disc: false,
            has_window: false,
            accepts_each_certificate: false,
            stalls: Stalls::default(),
        };
        let mut options = options.iter();
        while let Some(&option) = options.next() {
            request.add_option(option, &mut options)?;
        }
        if request.adds_closed_time && request.syscon_state.is_none() {
            return Err("--add-closed-time needs --syscon-state".into());
        }
        if request.disc.is_none() && !request.region_codes.is_empty() {
            return Err("--disc-region needs --disc".into());
        }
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
                self.nand_changes = Some(file);
            }
            "--syscon-state" => {
                let file = values.next().ok_or("--syscon-state needs a file")?;
                self.syscon_state = Some(file);
            }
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
                self.disc = Some(file);
            }
            "--add-closed-time" => self.adds_closed_time = true,
            "--disc-region" => {
                let code = values.next().ok_or("--disc-region needs a code")?;
                self.region_codes.push(parse_region_code(code)?);
            }
            "--refuse-disc" => self.refuses_disc = true,
            "--accept-certificates" => self.accepts_each_certificate = true,
            "--window" => self.has_window = true,
            "--fast-stalls" => self.stalls = Stalls::Fast,
            _ => return Err(format!("unknown option of --boot: {option}").into()),
        }
        Ok(())
    }

    fn open_disc(&self, file: &str) -> Result<IsoFile> {
        let mut disc = IsoFile::open(file)?;
        if !self.region_codes.is_empty() {
            disc.set_region_codes(&self.region_codes);
        }
        Ok(disc)
    }

    /// Shows each error of the run itself, because the window can stay open after it.
    pub fn run(&self) -> Result<ExitCode> {
        let states = States::new(&self.states, self.files[0], self.files[1])?;
        self.examine_kept_files()?;
        let mut machine = boot::load(
            self.files,
            self.accepts_each_certificate,
            graphics::engine(self.stalls),
        )?;
        let (nand_changes, syscon_state) = self.continue_last_run(&mut machine)?;
        if self.refuses_disc {
            machine.refuse_discs();
        }
        if let Some(file) = self.disc {
            machine.insert_disc(Box::new(self.open_disc(file)?));
        }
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
        let next_pause = |step| {
            let end = frame(step).saturating_mul(STEPS_PER_FRAME);
            states.next_after(step).map_or(end, |save| save.min(end))
        };
        let result = boot::run(&mut machine, steps, next_pause, |machine, step| {
            states.save(machine, step)?;
            if !step.is_multiple_of(STEPS_PER_FRAME) && step != self.steps {
                return Ok(ControlFlow::Continue(()));
            }
            if let Some(series) = &mut series {
                series.end_frame(|| Ok(machine.picture()?))?;
            }
            let (flow, buttons) = host.end_frame(machine)?;
            machine.set_buttons(self.presses.join(frame(step), buttons));
            Ok(flow)
        });
        // Do this first, because the report can fail and the window can stay open.
        let kept = [
            nand_changes.map_or(Ok(()), |file| file.save(&machine.nand.changes())),
            syscon_state.map_or(Ok(()), |file| {
                file.save(&machine.syscon_state(), SystemTime::now())
            }),
        ];
        let code = self.report(&mut machine, result, kept)?;
        if let Some(series) = &series {
            println!("{series}");
        }
        if let Host::Window(window) = &mut host {
            window.hold(machine.picture()?.as_deref())?;
        }
        Ok(code)
    }

    /// A saved state already has the data of these files, so the two together are an error.
    fn examine_kept_files(&self) -> Result<()> {
        let files = [
            ("--nand-changes", self.nand_changes),
            ("--syscon-state", self.syscon_state),
        ];
        for (option, file) in files {
            if let Some(file) = file
                && self.states.has_load()
                && fs::exists(file)?
            {
                let reason = "because the state already has this data";
                return Err(format!("{file}: {option} needs a new file, {reason}").into());
            }
        }
        Ok(())
    }

    /// Gives the kept data to the machine. The run writes the files again at its end.
    fn continue_last_run(
        &self,
        machine: &mut Machine,
    ) -> Result<(Option<NandChanges>, Option<SysconState>)> {
        let open = |file| NandChanges::open(file, self.files[1]);
        let nand_changes = self.nand_changes.map(open).transpose()?;
        if let Some(changes) = &nand_changes {
            machine.nand.apply(changes.pages());
        }
        let syscon_state = self.syscon_state.map(SysconState::open).transpose()?;
        if let Some(last_run) = syscon_state.as_ref().and_then(SysconState::last_run) {
            machine.set_syscon_state(&self.state_at_start(last_run));
        }
        Ok((nand_changes, syscon_state))
    }

    /// The time of the host changes the run only with the option of the user.
    fn state_at_start(&self, last_run: &LastRun) -> KeptState {
        let mut state = last_run.state.clone();
        if self.adds_closed_time {
            match last_run.closed_time(SystemTime::now()) {
                Ok(time) => state.add_time(time),
                Err(difference) => eprintln!(
                    "warning: the time of the host went back by {} seconds, so the clock of \
                     the console continues from the last run",
                    difference.as_secs()
                ),
            }
        }
        state
    }

    fn report(
        &self,
        machine: &mut Machine,
        result: Result<String>,
        kept: [Result<()>; 2],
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

/// The number of the frame after this step. The first frame of the machine has the number 1.
fn frame(step: u64) -> u64 {
    step / STEPS_PER_FRAME + 1
}

/// Each disc has code 1 already.
fn parse_region_code(text: &str) -> Result<u32> {
    text.strip_prefix("0x")
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .filter(|code| *code > 1)
        .ok_or_else(|| {
            format!("the region code is {text}, but it must be from 0x2 to 0xFFFFFFFF").into()
        })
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
