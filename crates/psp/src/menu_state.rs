//! Saves one state from the menu bar and loads it again. See docs/menu-bar.md#save-and-load

use crate::{
    menu::Place,
    session::STEPS_PER_FRAME,
    slot::Slots,
    states::{self, LoadedFile, read_origin, replace_state},
};
use console_files::stick_image::{Changes, StickImage};
use psp_core::{machine::Machine, saved_state::Origin};
use std::{error::Error, mem};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct MenuState {
    file: String,
    boot_rom: String,
    nand: String,
    origin: Origin,
    last_step: u64,
    /// Exists after a save in this run.
    media: Option<Media>,
}

/// What a saved state does not have.
struct Media {
    stick: Option<Place>,
    stick_changes: Option<Changes>,
    disc: Option<Place>,
}

impl MenuState {
    /// The boot ROM and the NAND image identify the run.
    pub fn new(file: &str, boot_rom: &str, nand: &str, last_step: u64) -> Result<Self> {
        examine(file)?;
        Ok(Self {
            file: file.to_owned(),
            boot_rom: boot_rom.to_owned(),
            nand: nand.to_owned(),
            origin: read_origin(boot_rom, nand)?,
            last_step,
            media: None,
        })
    }

    pub fn save(&mut self, machine: &mut Machine, step: u64, slots: &Slots) -> Result<()> {
        // The user can put a different file there during the run.
        examine(&self.file)?;
        replace_state(machine, &self.origin, step, &self.file)?;
        self.media = Some(slots.media());
        Ok(())
    }

    /// Gives the old machine and the step of the new one. An error does not change the machine.
    pub fn replace(
        &self,
        machine: &mut Machine,
        slots: &mut Slots,
        make: impl FnOnce() -> Result<Machine>,
    ) -> Result<(Machine, u64)> {
        let (new, step) = self.load(slots, make)?;
        Ok((mem::replace(machine, new), step))
    }

    /// The bar has space for the reason, but not also for the path.
    pub fn reason<'a>(&self, error: &'a str) -> &'a str {
        let rest = error.strip_prefix(self.file.as_str());
        rest.and_then(|rest| rest.strip_prefix(": "))
            .unwrap_or(error)
    }

    /// `make` gives a new machine without media. After an error, the slots continue with the old
    /// one.
    pub fn load(
        &self,
        slots: &mut Slots,
        make: impl FnOnce() -> Result<Machine>,
    ) -> Result<(Machine, u64)> {
        let present = slots.media();
        let saved = self.media.as_ref().unwrap_or(&present);
        let (machine, step) =
            slots.try_with_changes(saved, &present, || self.load_with(slots, saved, make))?;
        slots.go_to(saved, step / STEPS_PER_FRAME);
        Ok((machine, step))
    }

    fn load_with(
        &self,
        slots: &Slots,
        media: &Media,
        make: impl FnOnce() -> Result<Machine>,
    ) -> Result<(Machine, u64)> {
        let file = LoadedFile::read(&self.file)?;
        let mut machine = make()?;
        slots.fill(&mut machine, media);
        // The user can change the two files during the run.
        let origin = read_origin(&self.boot_rom, &self.nand)?;
        let (machine, step) = file.load(machine, &origin)?;
        if step >= self.last_step {
            let Self {
                file, last_step, ..
            } = self;
            let steps = format!("step {step}, but the run ends at step {last_step}");
            return Err(format!("{file}: the state is from {steps}").into());
        }
        Ok((machine, step))
    }
}

impl Slots {
    fn media(&self) -> Media {
        Media {
            stick: self.stick.place(),
            stick_changes: self.stick.image().map(StickImage::changes),
            disc: self.disc.place(),
        }
    }

    /// Each error puts the present changes back, because the old machine continues with them.
    fn try_with_changes<T>(
        &self,
        saved: &Media,
        present: &Media,
        action: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        self.set_stick_changes(saved);
        action().inspect_err(|_| self.set_stick_changes(present))
    }

    fn set_stick_changes(&self, media: &Media) {
        if let (Some(image), Some(changes)) = (self.stick.image(), &media.stick_changes) {
            image.set_changes(changes.clone());
        }
    }

    fn fill(&self, machine: &mut Machine, media: &Media) {
        if let Some(place) = media.stick {
            self.stick.fill(machine, place);
        }
        if let Some(place) = media.disc {
            self.disc.fill(machine, place);
        }
    }

    fn go_to(&mut self, media: &Media, last_frame: u64) {
        if let Some(place) = media.stick {
            self.stick.go_to(place, last_frame);
        }
        if let Some(place) = media.disc {
            self.disc.go_to(place, last_frame);
        }
    }
}

fn examine(file: &str) -> Result<()> {
    states::examine(file).map_err(|error| format!("{file}: {error}").into())
}
