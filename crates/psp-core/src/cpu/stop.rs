use std::fmt;

use super::Instruction;
use crate::{address::VirtAddr, fault::Fault};

/// The CPU cannot continue. `pc` is the address of the instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub pc: VirtAddr,
    pub cause: StopCause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopCause {
    Unknown(Instruction),
    Fault(Fault),
    /// We do not know how a console translates this address.
    Segment(VirtAddr),
    /// We do not know the address of the handler.
    Exception(Exception),
}

/// See docs/hardware/cpu.md#exceptions
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exception {
    AddressLoad(VirtAddr),
    AddressStore(VirtAddr),
    Overflow,
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the CPU stopped at {}: ", self.pc)?;
        match self.cause {
            StopCause::Unknown(instruction) => write!(f, "unknown instruction {instruction}"),
            StopCause::Fault(fault) => write!(f, "{fault}"),
            StopCause::Segment(at) => write!(f, "no translation for the address {at}"),
            StopCause::Exception(exception) => write!(f, "no handler for {exception:?}"),
        }
    }
}

impl std::error::Error for Stop {}
