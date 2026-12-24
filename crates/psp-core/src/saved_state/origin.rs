use super::{SectionId, StateError, StateFile};
use crate::crypto::sha1::sha1;

const SECTION: SectionId = SectionId {
    name: "origin",
    version: 1,
};

/// Identifies the files of the user that the state does not contain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    boot_rom: [u8; 20],
    nand_image: [u8; 20],
}

impl Origin {
    /// Needs the bytes of the files, without the changes of a run.
    pub fn new(boot_rom: &[u8], nand_image: &[u8]) -> Self {
        Self {
            boot_rom: sha1(boot_rom),
            nand_image: sha1(nand_image),
        }
    }

    pub fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            boot_rom,
            nand_image,
        } = self;
        file.section(SECTION, |section| {
            section.value(boot_rom)?;
            section.value(nand_image)
        })
    }

    /// Compares the files of this run with the files of the state. The result tells if the boot
    /// ROM is the same. A different one is an error only while the CPU can read it.
    pub fn check(&self, saved: &Self, is_rom_visible: bool) -> Result<bool, StateError> {
        let has_same_rom = self.boot_rom == saved.boot_rom;
        if self.nand_image != saved.nand_image {
            Err(StateError::Image)
        } else if is_rom_visible && !has_same_rom {
            Err(StateError::BootRom)
        } else {
            Ok(has_same_rom)
        }
    }
}
