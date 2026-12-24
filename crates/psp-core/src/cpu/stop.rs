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
    Syscall,
    Breakpoint,
    /// An instruction for a coprocessor that is off.
    Coprocessor(u32),
    Interrupt,
}

/// The reason why an instruction did not complete.
#[derive(Debug)]
pub(super) enum Trap {
    Exception(Exception),
    Stop(StopCause),
}

impl Trap {
    pub fn unknown(instruction: Instruction) -> Self {
        Self::Stop(StopCause::Unknown(instruction))
    }
}

impl From<Exception> for Trap {
    fn from(exception: Exception) -> Self {
        Self::Exception(exception)
    }
}

impl From<Fault> for Trap {
    fn from(fault: Fault) -> Self {
        Self::Stop(StopCause::Fault(fault))
    }
}

impl From<Trap> for StopCause {
    fn from(trap: Trap) -> Self {
        match trap {
            Trap::Exception(exception) => Self::Exception(exception),
            Trap::Stop(cause) => cause,
        }
    }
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
