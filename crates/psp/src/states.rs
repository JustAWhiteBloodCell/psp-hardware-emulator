//! Saves the state of the machine in files and loads it. See docs/design.md#saved-states

use console_files::output;
use psp_core::{
    machine::Machine,
    saved_state::{MAGIC, Origin},
};
use std::{error::Error, fs, io::ErrorKind, ops::Range, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The options of the user.
#[derive(Default)]
pub struct Options<'a> {
    saves: Vec<Save<'a>>,
    load: Option<&'a str>,
}

struct Save<'a> {
    file: &'a str,
    step: u64,
}

impl<'a> Options<'a> {
    pub fn add_save(&mut self, file: &'a str, step: &str) -> Result<()> {
        let step = step
            .parse()
            .map_err(|error| format!("STEP is {step}: {error}"))?;
        self.saves.push(Save { file, step });
        Ok(())
    }

    pub fn set_load(&mut self, file: &'a str) {
        self.load = Some(file);
    }

    pub fn has_load(&self) -> bool {
        self.load.is_some()
    }
}

pub struct States<'a> {
    options: &'a Options<'a>,
    /// Exists if there is an option, because the hash of the NAND image needs time.
    origin: Option<Origin>,
    loaded: Option<LoadedFile<'a>>,
}

pub(crate) struct LoadedFile<'a> {
    file: &'a str,
    bytes: Vec<u8>,
}

impl<'a> States<'a> {
    pub fn new(options: &'a Options<'a>, boot_rom: &str, nand: &str) -> Result<Self> {
        for save in &options.saves {
            examine(save.file).map_err(|error| format!("{}: {error}", save.file))?;
        }
        let origin = if options.saves.is_empty() && options.load.is_none() {
            None
        } else {
            Some(read_origin(boot_rom, nand)?)
        };
        let loaded = options.load.map(LoadedFile::read).transpose()?;
        Ok(Self {
            options,
            origin,
            loaded,
        })
    }

    /// The steps that the machine did before the save. Without a load, this is 0.
    pub fn first_step(&self) -> Result<u64> {
        self.loaded.as_ref().map_or(Ok(0), |loaded| {
            let step = Machine::saved_step(&loaded.bytes);
            Ok(step.map_err(|error| format!("{}: {error}", loaded.file))?)
        })
    }

    /// Gives the machine and the steps that it did before.
    pub fn load(&self, machine: Machine) -> Result<(Machine, u64)> {
        match (&self.loaded, &self.origin) {
            (Some(file), Some(origin)) => file.load(machine, origin),
            _ => Ok((machine, 0)),
        }
    }

    /// Each save must be in the steps of the run.
    pub fn examine_steps(&self, steps: &Range<u64>) -> Result<()> {
        let Range { start, end } = steps;
        if start > end {
            return Err(format!("STEPS is {end}, but the state is from step {start}").into());
        }
        let is_outside = |save: &&Save<'_>| save.step <= *start || save.step > *end;
        self.options
            .saves
            .iter()
            .find(is_outside)
            .map_or(Ok(()), |Save { file, step }| {
                let steps = format!("the run is from step {start} to step {end}");
                Err(format!("{file}: there is no save at step {step}, because {steps}").into())
            })
    }

    pub fn next_after(&self, step: u64) -> Option<u64> {
        let steps = self.options.saves.iter().map(|save| save.step);
        steps.filter(|&next| next > step).min()
    }

    pub fn save(&self, machine: &mut Machine, step: u64) -> Result<()> {
        let Some(origin) = &self.origin else {
            return Ok(());
        };
        for save in self.options.saves.iter().filter(|save| save.step == step) {
            replace_state(machine, origin, step, save.file)?;
        }
        Ok(())
    }
}

impl<'a> LoadedFile<'a> {
    pub(crate) fn read(file: &'a str) -> Result<Self> {
        let bytes = fs::read(file).map_err(|error| format!("{file}: {error}"))?;
        Ok(Self { file, bytes })
    }

    /// Gives the machine and the steps that it did before.
    pub(crate) fn load(&self, machine: Machine, origin: &Origin) -> Result<(Machine, u64)> {
        let Self { file, bytes } = self;
        let loaded = machine
            .load_state(origin, bytes)
            .map_err(|error| format!("{file}: {error}"))?;
        if loaded.has_different_boot_rom {
            eprintln!("warning: {file}: the state is from a run with a different boot ROM");
        }
        Ok((loaded.machine, loaded.step))
    }
}

pub(crate) fn read_origin(boot_rom: &str, nand: &str) -> Result<Origin> {
    Ok(Origin::new(&fs::read(boot_rom)?, &fs::read(nand)?))
}

/// An error keeps the old file. The caller examines the file before.
pub(crate) fn replace_state(
    machine: &mut Machine,
    origin: &Origin,
    step: u64,
    file: &str,
) -> Result<()> {
    let bytes = machine
        .save_state(origin, step)
        .map_err(|error| format!("{file}: {error}"))?;
    output::replace(Path::new(file), &bytes)
}

/// A save can replace a saved state, but no other file.
pub(crate) fn examine(file: &str) -> Result<()> {
    match fs::read(file) {
        Ok(bytes) if bytes.starts_with(&MAGIC) => Ok(()),
        Ok(_) => Err("this file is not a saved state, so the save does not replace it".into()),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            output::examine_folder(Path::new(file))
        }
        Err(error) => Err(error.into()),
    }
}
