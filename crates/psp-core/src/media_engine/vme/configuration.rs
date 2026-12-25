//! The words that tell the VME what a run does. See docs/hardware/vme.md#configurations

use super::{fields::Words, program::Program};
use crate::{
    address::PhysAddr,
    device::Device,
    fault::Fault,
    media_engine::MediaEngine,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "VME configuration";
const WORDS: usize = 105;
pub(super) const SIZE: u32 = 4 * WORDS as u32;

/// A run does not change the words, and the program can change some of them between two runs.
pub(super) struct Configuration {
    words: [u32; WORDS],
}

impl Default for Configuration {
    fn default() -> Self {
        Self { words: [0; WORDS] }
    }
}

impl MediaEngine {
    pub(super) fn load_configuration(
        &mut self,
        from: PhysAddr,
        shared: &mut Memory,
    ) -> Result<(), Fault> {
        let mut words = [0; WORDS];
        for (word, at) in words.iter_mut().zip((from.0..).step_by(4)) {
            let at = PhysAddr(at);
            *word = u32::from_le_bytes(self.memory(at, shared)?.read(at)?);
        }
        self.vme.configuration.borrow_mut().words = words;
        Ok(())
    }
}

impl Configuration {
    pub(super) fn program(&self) -> Result<Program, Fault> {
        Program::new(&Words(&self.words))
    }
}

impl Device for Configuration {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        let word = self.words.get(offset as usize / 4);
        word.copied().ok_or(absent(offset))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let word = self.words.get_mut(offset as usize / 4);
        *word.ok_or(absent(offset))? = value;
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self { words } = self;
        file.section(id, |section| section.value(words))
    }
}

fn absent(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
