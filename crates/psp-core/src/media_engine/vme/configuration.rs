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

/// The VME has two configurations, so the program can prepare the next run during a run. The
/// load, the CPU and the run all use the selected one.
pub(super) struct Configurations {
    words: [[u32; WORDS]; 2],
    is_second_selected: bool,
}

impl Default for Configurations {
    fn default() -> Self {
        Self {
            words: [[0; WORDS]; 2],
            is_second_selected: false,
        }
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
        *self.vme.configurations.borrow_mut().selected() = words;
        Ok(())
    }
}

impl Configurations {
    fn selected(&mut self) -> &mut [u32; WORDS] {
        &mut self.words[usize::from(self.is_second_selected)]
    }

    pub(super) fn select_other(&mut self) {
        self.is_second_selected = !self.is_second_selected;
    }

    /// Gives the selected configuration the words of the other one.
    pub(super) fn copy_other(&mut self) {
        *self.selected() = self.words[usize::from(!self.is_second_selected)];
    }

    pub(super) fn program(&mut self) -> Result<Program, Fault> {
        Program::new(&Words(self.selected()))
    }
}

impl Device for Configurations {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        let word = self.selected().get(offset as usize / 4);
        word.copied().ok_or(absent(offset))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let word = self.selected().get_mut(offset as usize / 4);
        *word.ok_or(absent(offset))? = value;
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 2,
        };
        let Self {
            words,
            is_second_selected,
        } = self;
        file.section(id, |section| {
            section.value(words)?;
            section.value(is_second_selected)
        })
    }
}

fn absent(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
