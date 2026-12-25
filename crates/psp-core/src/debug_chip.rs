//! A chip that the IPL of 6.61 looks for. See docs/hardware/sysreg.md#the-chip-at-0x11800000

use crate::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "chip at 0x11800000";
const NUMBER: u32 = 0;

/// We know only one read, and not its answer.
pub struct DebugChip {
    warnings: Warnings,
}

impl Default for DebugChip {
    fn default() -> Self {
        Self {
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl Device for DebugChip {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Err(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_register(offset))
    }

    fn read_narrow(&mut self, offset: u32, width: Narrow) -> Option<Result<u32, Fault>> {
        if (offset, width) != (NUMBER, Narrow::Bits16) {
            return None;
        }
        self.warnings
            .add("invented the 16 bits at the offset", offset);
        Some(Ok(0))
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self { warnings } = self;
        file.section(id, |section| section.value(warnings))
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
