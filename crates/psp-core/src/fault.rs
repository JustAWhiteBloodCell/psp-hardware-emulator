use crate::address::PhysAddr;
use std::fmt;

/// An access that the emulator cannot do correctly. The machine stops on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Unmapped(PhysAddr),
    Unaligned(PhysAddr),
    ReadOnly(PhysAddr),
    /// A device register that we do not emulate.
    Register {
        device: &'static str,
        offset: u32,
    },
    /// A device operation that we do not emulate.
    Unsupported {
        device: &'static str,
        what: &'static str,
        value: u32,
    },
    /// The GPU of the host did not do its work.
    Renderer,
    /// A device access that is not 32 bits wide.
    Width(PhysAddr),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unmapped(at) => write!(f, "no memory or device at {at}"),
            Self::Unaligned(at) => write!(f, "the address {at} is not aligned"),
            Self::ReadOnly(at) => write!(f, "write to read-only memory at {at}"),
            Self::Register { device, offset } => {
                write!(f, "unknown {device} register at offset {offset:#x}")
            }
            Self::Unsupported {
                device,
                what,
                value,
            } => write!(f, "{device} does not support {what} {value:#x}"),
            Self::Renderer => write!(f, "the renderer stopped after an error of the GPU"),
            Self::Width(at) => write!(f, "device access at {at} is not 32 bits wide"),
        }
    }
}

impl std::error::Error for Fault {}
