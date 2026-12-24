//! Runs the machine and shows what it did.

use crate::{boot, graphics, ppm, window::Window};
use psp_core::{
    machine::Machine,
    screen::{HEIGHT, WIDTH},
};
use std::{
    error::Error,
    fs,
    io::{self, Write},
    ops::ControlFlow,
    process::ExitCode,
};

/// 525 x 286 pixels at 9 MHz, with a CPU of 222 MHz. See docs/hardware/display.md.
const STEPS_PER_FRAME: u64 = 3_703_700;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The arguments after `--boot`.
pub struct Request<'a> {
    files: [&'a str; 3],
    steps: u64,
    picture: Option<&'a str>,
    has_window: bool,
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
            has_window: false,
        };
        let mut options = options.iter();
        while let Some(&option) = options.next() {
            match option {
                "--picture" => {
                    let file = options.next().ok_or("--picture needs a file")?;
                    request.picture = Some(file);
                }
                "--window" => request.has_window = true,
                _ => return Err(format!("unknown option of --boot: {option}").into()),
            }
        }
        Ok(request)
    }

    /// Shows each error of the run itself, because the window can stay open after it.
    pub fn run(&self) -> Result<ExitCode> {
        let mut machine = boot::load(self.files, graphics::engine())?;
        let mut window = self.has_window.then(Window::open).transpose()?;
        let result =
            boot::run(
                &mut machine,
                self.steps,
                STEPS_PER_FRAME,
                |machine| match &mut window {
                    Some(window) => {
                        let flow = window.show(machine.picture()?.as_deref())?;
                        machine.set_buttons(window.take_buttons());
                        machine.set_stick(window.stick());
                        Ok(flow)
                    }
                    None => Ok(ControlFlow::Continue(())),
                },
            );
        let code = self.report(&mut machine, result)?;
        if let Some(window) = &mut window {
            window.hold(machine.picture()?.as_deref())?;
        }
        Ok(code)
    }

    fn report(&self, machine: &mut Machine, result: Result<String>) -> Result<ExitCode> {
        show_debug_text(&machine.take_debug_text())?;
        for warning in machine.warnings() {
            eprintln!("warning: {warning}");
        }
        let saved = match self.picture {
            Some(file) => save_picture(machine, file),
            None => Ok(()),
        };
        let mut code = ExitCode::SUCCESS;
        for part in [result.map(|text| println!("{text}")), saved] {
            if let Err(error) = part {
                eprintln!("{error}");
                code = ExitCode::FAILURE;
            }
        }
        Ok(code)
    }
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
