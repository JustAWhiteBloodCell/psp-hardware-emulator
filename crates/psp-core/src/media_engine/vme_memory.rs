//! The local buffers of the VME. See docs/hardware/media-engine.md#memory-of-the-vme

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "VME memory";
/// The bytes from the first group of buffers to the end of the second one.
pub(super) const SIZE: u32 = 0x2_8000;
/// The number of words in one buffer.
pub(super) const BUFFER: u32 = 0x800;
/// Bit 15 of the address of a word selects the group.
pub(super) const GROUP: u32 = 0x8000;
const GROUP_WORDS: u32 = 4 * BUFFER;
const WORDS: usize = 2 * GROUP_WORDS as usize;

/// The address of a word is its offset for the CPU, divided by 4.
pub(super) struct VmeMemory {
    words: Vec<u32>,
}

impl Default for VmeMemory {
    fn default() -> Self {
        Self {
            words: vec![0; WORDS],
        }
    }
}

impl VmeMemory {
    /// Returns nothing if no buffer has this address.
    pub(super) fn word(&self, address: u32) -> Option<u32> {
        index(address).map(|index| self.words[index])
    }

    /// Returns nothing if no buffer has this address.
    pub(super) fn set_word(&mut self, address: u32, value: u32) -> Option<()> {
        self.words[index(address)?] = extend(value);
        Some(())
    }
}

fn index(address: u32) -> Option<usize> {
    let group = address / GROUP;
    let word = address % GROUP;
    let is_present = group < 2 && word < GROUP_WORDS;
    is_present.then_some((group * GROUP_WORDS + word) as usize)
}

/// A word has 24 bits, and the CPU sees the sign in the other ones.
fn extend(value: u32) -> u32 {
    (value.cast_signed() << 8 >> 8).cast_unsigned()
}

impl Device for VmeMemory {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.word(offset / 4).ok_or(absent(offset))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        self.set_word(offset / 4, value).ok_or(absent(offset))
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self { words } = self;
        file.section(id, |section| {
            words.iter_mut().try_for_each(|word| section.value(word))?;
            let has_signs = words.iter().all(|&word| word == extend(word));
            section.check(has_signs, "a word of the VME")
        })
    }
}

fn absent(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
