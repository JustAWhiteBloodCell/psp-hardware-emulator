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
    /// A word is nothing if a run that we did not do possibly changed it.
    words: Vec<Option<u32>>,
}

impl Default for VmeMemory {
    fn default() -> Self {
        Self {
            words: vec![Some(0); WORDS],
        }
    }
}

impl VmeMemory {
    /// Returns nothing if no buffer has this address, and a fault if we do not know the word.
    pub(super) fn word(&self, address: u32) -> Option<Result<u32, Fault>> {
        let word = self.words[index(address)?];
        Some(word.ok_or(Fault::Unsupported {
            device: DEVICE,
            what: "a word that an unknown run possibly changed",
            value: address,
        }))
    }

    /// Call it for a run that we do not do.
    pub(super) fn forget(&mut self) {
        self.words.fill(None);
    }

    pub(super) fn forget_word(&mut self, address: u32) {
        if let Some(index) = index(address) {
            self.words[index] = None;
        }
    }

    pub(super) fn number(&self, address: u32) -> Result<i32, Fault> {
        let word = self.word(address).ok_or(absent(4 * address))??;
        Ok(word.cast_signed())
    }

    pub(super) fn set_number(&mut self, address: u32, value: i32) -> Result<(), Fault> {
        let written = self.set_word(address, value.cast_unsigned());
        written.ok_or(absent(4 * address))
    }

    /// Returns nothing if no buffer has this address.
    pub(super) fn set_word(&mut self, address: u32, value: u32) -> Option<()> {
        self.words[index(address)?] = Some(extend(value));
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
pub(super) fn extend(value: u32) -> u32 {
    (value.cast_signed() << 8 >> 8).cast_unsigned()
}

impl Device for VmeMemory {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.word(offset / 4).ok_or(absent(offset))?
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        self.set_word(offset / 4, value).ok_or(absent(offset))
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 2,
        };
        let Self { words } = self;
        file.section(id, |section| {
            words.iter_mut().try_for_each(|word| section.value(word))?;
            let has_signs = words.iter().flatten().all(|&word| word == extend(word));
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
