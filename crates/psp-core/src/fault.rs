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
    /// A field of a configuration that we do not emulate.
    Field {
        device: &'static str,
        what: &'static str,
        offset: u32,
        value: u32,
    },
    /// A device operation that we do not emulate.
    Unsupported {
        device: &'static str,
        what: &'static str,
        value: u32,
    },
    /// Inputs for which we do not know the result of an operation.
    Inputs {
        device: &'static str,
        operation: u32,
        /// What we do not know.
        reason: &'static str,
        front: u32,
        back: u32,
    },
    /// The GPU of the host did not do its work.
    Renderer,
    /// The device has no registers with the width of this access.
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
            Self::Field {
                device,
                what,
                offset,
                value,
            } => write!(
                f,
                "{device} does not support {what} of the value {value:#x} at offset {offset:#x}"
            ),
            Self::Inputs {
                device,
                operation,
                reason,
                front,
                back,
            } => write!(
                f,
                "{device} does not know {reason} of the operation {operation:#x} \
                 for the front input {front:#x} and the back input {back:#x}"
            ),
            Self::Renderer => write!(f, "the renderer stopped after an error of the GPU"),
            Self::Width(at) => write!(
                f,
                "the device at {at} does not know an access of this width"
            ),
        }
    }
}

impl std::error::Error for Fault {}
