use std::fmt;

/// The emulator continued, but it did not do all the work of the hardware.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// See docs/hardware/media-engine.md#emulation
    VmeTransfer { command: u32 },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VmeTransfer { command } => {
                write!(
                    f,
                    "the DMA of the VME copied nothing for command {command:#x}"
                )
            }
        }
    }
}
