//! See docs/design.md#saved-states

use super::{Machine, parts::earlier_warnings};
use crate::{
    cpu_clock,
    saved_state::{Origin, SectionId, StateError, StateFile},
    warning::Warnings,
};

const CPU: SectionId = SectionId {
    name: "CPU",
    version: 1,
};
const RUN: SectionId = SectionId {
    name: "run",
    version: 2,
};

/// A machine that continues from a saved state.
pub struct Loaded {
    pub machine: Machine,
    /// The steps before the save.
    pub step: u64,
    /// The boot ROM of this run is not the one of the state. The CPU cannot read it now.
    pub has_different_boot_rom: bool,
}

impl Machine {
    /// Saves the state after this number of steps.
    pub fn save_state(&mut self, origin: &Origin, step: u64) -> Result<Vec<u8>, StateError> {
        self.state_file(origin, step)?.into_bytes()
    }

    /// The same bytes without the hash, to compare two machines. This is much faster. A file always
    /// needs the hash, and `load_state` refuses these bytes.
    pub fn state_without_hash(
        &mut self,
        origin: &Origin,
        step: u64,
    ) -> Result<Vec<u8>, StateError> {
        self.state_file(origin, step)?.bytes_without_hash()
    }

    fn state_file(
        &mut self,
        origin: &Origin,
        mut step: u64,
    ) -> Result<StateFile<'static>, StateError> {
        self.bus.write_back().map_err(StateError::WriteBack)?;
        let mut file = StateFile::save();
        origin.clone().state(&mut file)?;
        self.state(&mut file, &mut step)?;
        Ok(file)
    }

    /// The step of a state, without a load. A program can prepare the new machine with it.
    pub fn saved_step(bytes: &[u8]) -> Result<u64, StateError> {
        let mut file = StateFile::load(bytes)?;
        Origin::new(&[], &[]).state(&mut file)?;
        let mut step = 0;
        run_state(&mut file, &mut step, &mut earlier_warnings())?;
        Ok(step)
    }

    /// Takes a new machine, so that nobody can use it after an error.
    pub fn load_state(mut self, origin: &Origin, bytes: &[u8]) -> Result<Loaded, StateError> {
        let mut file = StateFile::load(bytes)?;
        let mut saved = origin.clone();
        saved.state(&mut file)?;
        let mut step = 0;
        self.state(&mut file, &mut step)?;
        file.end()?;
        let has_same_rom = origin.check(&saved, self.bus.memory.has_boot_rom())?;
        Ok(Loaded {
            machine: self,
            step,
            has_different_boot_rom: !has_same_rom,
        })
    }

    fn state(&mut self, file: &mut StateFile<'_>, step: &mut u64) -> Result<(), StateError> {
        let Self {
            cpu,
            cpu_clock,
            media_engine,
            bus,
            // The slots on the bus save these parts.
            nand: _,
            system_registers: _,
            clock_ratio: _,
            interrupt_controller: _,
            scanout: _,
            audio: _,
            i2c: _,
            dma_controller: _,
            dma_to_media_engine: _,
            color_conversion: _,
            debug_uart: _,
            pins: _,
            kept,
            // It is false in a new machine, so the next step examines all lines.
            is_settled: _,
            power,
            earlier_warnings,
        } = self;
        run_state(file, step, earlier_warnings)?;
        file.section(CPU, |section| cpu.state(section))?;
        cpu.vfpu.state_of_warnings(file)?;
        bus.state(file)?;
        *power = kept.syscon.borrow().power();
        file.scope("Media Engine ", |file| media_engine.saved_state(file))?;
        // An old state does not have it.
        if !file.is_without(cpu_clock::STATE) {
            cpu_clock.state(file)?;
        }
        // The registers of an old state give the speed. For all other states, this changes nothing.
        self.find_speed();
        Ok(())
    }
}

fn run_state(
    file: &mut StateFile<'_>,
    step: &mut u64,
    earlier_warnings: &mut Warnings,
) -> Result<(), StateError> {
    file.section(RUN, |section| {
        section.value(step)?;
        section.value(earlier_warnings)
    })
}
