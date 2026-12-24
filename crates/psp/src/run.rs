//! Runs the machine and shows what it did.

use crate::{
    boot, graphics, iso_file::IsoFile, nand_changes::NandChanges, ppm, presses::Presses,
    series::Series, syscon_state::SysconState, window::Window,
};
use psp_core::{
    buttons::Buttons,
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
    /// The file that keeps the changes to the NAND.
    nand_changes: Option<&'a str>,
    /// The file that keeps the clock and the memory of syscon.
    syscon_state: Option<&'a str>,
    presses: Presses,
    disc: Option<&'a str>,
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
            presses: Presses::default(),
            disc: None,
            has_window: false,
            accepts_each_certificate: false,
            stalls: Stalls::default(),
        };
        let mut options = options.iter();
        while let Some(&option) = options.next() {
            request.add_option(option, &mut options)?;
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
            "--accept-certificates" => self.accepts_each_certificate = true,
            "--window" => self.has_window = true,
            "--fast-stalls" => self.stalls = Stalls::Fast,
            _ => return Err(format!("unknown option of --boot: {option}").into()),
        }
        Ok(())
    }

    /// Shows each error of the run itself, because the window can stay open after it.
    pub fn run(&self) -> Result<ExitCode> {
        let mut machine = boot::load(
            self.files,
            self.accepts_each_certificate,
            graphics::engine(self.stalls),
        )?;
        let (nand_changes, syscon_state) = self.continue_last_run(&mut machine)?;
        if let Some(file) = self.disc {
            machine.insert_disc(Box::new(IsoFile::open(file)?));
        }
        let mut window = self.has_window.then(Window::open).transpose()?;
        let mut series = self
            .pictures
            .map(|(folder, interval)| Series::new(folder.into(), interval));
        let mut frame = 1;
        machine.set_buttons(self.presses.join(frame, Buttons::default()));
        let result = boot::run(&mut machine, self.steps, STEPS_PER_FRAME, |machine| {
            if let Some(series) = &mut series {
                series.end_frame(|| Ok(machine.picture()?))?;
            }
            let (flow, buttons) = match &mut window {
                Some(window) => show_frame(machine, window)?,
                None => (ControlFlow::Continue(()), Buttons::default()),
            };
            frame += 1;
            machine.set_buttons(self.presses.join(frame, buttons));
            Ok(flow)
        });
        // Do this first, because the report can fail and the window can stay open.
        let kept = [
            nand_changes.map_or(Ok(()), |file| file.save(&machine.nand.changes())),
            syscon_state.map_or(Ok(()), |file| file.save(&machine.syscon_state())),
        ];
        let code = self.report(&mut machine, result, kept)?;
        if let Some(series) = &series {
            println!("{series}");
        }
        if let Some(window) = &mut window {
            window.hold(machine.picture()?.as_deref())?;
        }
        Ok(code)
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
        if let Some(state) = syscon_state.as_ref().and_then(SysconState::state) {
            machine.set_syscon_state(state);
        }
        Ok((nand_changes, syscon_state))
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

/// Returns the buttons that the user pressed during this frame.
fn show_frame(machine: &mut Machine, window: &mut Window) -> Result<(ControlFlow<()>, Buttons)> {
    let flow = window.show(machine.picture()?.as_deref())?;
    machine.set_stick(window.stick());
    Ok((flow, window.take_buttons()))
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
