//! The unit that decodes video. See docs/hardware/media-engine.md#video-registers.

use crate::{
    fault::Fault,
    saved_state::{Section, StateError},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "video unit";
const RESET: u32 = 0;
/// Bit 0 is 1 if the unit can accept the next address of its data.
const STATUS: u32 = 0x200;

pub struct VideoUnit {
    /// The user selected this. No console does it.
    is_never_ready: bool,
    warnings: Warnings,
}

impl VideoUnit {
    pub(super) fn new() -> Self {
        Self {
            is_never_ready: false,
            warnings: Warnings::new(DEVICE),
        }
    }

    /// The firmware then gives its own error for each picture.
    pub fn keep_busy(&mut self) {
        self.is_never_ready = true;
    }

    pub fn warnings(&self) -> &[Warning] {
        self.warnings.list()
    }

    pub fn read(&mut self, number: u32) -> Result<u32, Fault> {
        if !self.is_never_ready || number != STATUS {
            return Err(unknown_register(number));
        }
        self.warnings
            .add("is never ready, so it gave 0 for register", number);
        Ok(0)
    }

    pub fn write(&mut self, number: u32, value: u32) -> Result<(), Fault> {
        match number {
            RESET => reset(value),
            0x111 | 0x112 | STATUS..=0x203 if self.is_never_ready => {
                self.warnings
                    .add("is never ready, so it ignored register", number);
                Ok(())
            }
            _ => Err(unknown_register(number)),
        }
    }

    /// The option belongs to the run, and not to the state.
    pub(crate) fn state(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            is_never_ready: _,
            warnings,
        } = self;
        section.value(warnings)
    }
}

/// We know only the values of the start code.
fn reset(value: u32) -> Result<(), Fault> {
    match value {
        0 | 1 => Ok(()),
        _ => Err(Fault::Unsupported {
            device: DEVICE,
            what: "the reset value",
            value,
        }),
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
