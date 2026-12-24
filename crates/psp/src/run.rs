//! Runs the machine and shows what it did.

use crate::{boot, graphics, ppm};
use psp_core::{
    machine::Machine,
    screen::{HEIGHT, WIDTH},
};
use std::{
    error::Error,
    fs,
    io::{self, Write},
    ops::ControlFlow,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The arguments after `--boot`.
pub struct Request<'a> {
    files: [&'a str; 3],
    steps: u64,
    picture: Option<&'a str>,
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
        };
        let mut options = options.iter();
        while let Some(&option) = options.next() {
            match option {
                "--picture" => {
                    let file = options.next().ok_or("--picture needs a file")?;
                    request.picture = Some(file);
                }
                _ => return Err(format!("unknown option of --boot: {option}").into()),
            }
        }
        Ok(request)
    }

    pub fn run(&self) -> Result<()> {
        let mut machine = boot::load(self.files, graphics::engine())?;
        let result = boot::run(&mut machine, self.steps, self.steps, |_| {
            Ok(ControlFlow::Continue(()))
        });
        show_debug_text(&machine.take_debug_text())?;
        for warning in machine.warnings() {
            eprintln!("warning: {warning}");
        }
        let saved = self
            .picture
            .map_or(Ok(()), |file| save_picture(&machine, file));
        // The reason of the stop is more important than the picture.
        if let (Err(_), Err(error)) = (&result, &saved) {
            eprintln!("{error}");
        }
        println!("{}", result?);
        saved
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
