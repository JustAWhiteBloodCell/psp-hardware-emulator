//! The control and status register. See docs/hardware/fpu.md#control-registers.

use super::{Stop, float::Rounding};
use crate::saved_state::{Section, StateError, Value};

const EXISTING_BITS: u32 = 0x0183_FFFF;
const CONDITION: u32 = 1 << 23;
const FLUSH: u32 = 1 << 24;
const FLAGS_SHIFT: u32 = 2;
const ENABLES_SHIFT: u32 = 7;
const CAUSE_SHIFT: u32 = 12;
const CAUSE_BITS: u32 = 0x3F << CAUSE_SHIFT;
const UNDERFLOW_ENABLE: u32 = Exceptions::UNDERFLOW.0 << ENABLES_SHIFT;
const UNIMPLEMENTED: u32 = 1 << 5;

/// The exceptions of one instruction, in the bit sequence of the register fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exceptions(u32);

impl Exceptions {
    pub const NONE: Self = Self(0);
    pub const INEXACT: Self = Self(1 << 0);
    pub const UNDERFLOW: Self = Self(1 << 1);
    pub const OVERFLOW: Self = Self(1 << 2);
    pub const DIVIDE_BY_ZERO: Self = Self(1 << 3);
    pub const INVALID: Self = Self(1 << 4);

    pub fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn when(self, active: bool) -> Self {
        if active { self } else { Self::NONE }
    }
}

#[derive(Clone, Copy, Default)]
#[repr(transparent)]
pub struct Status(u32);

impl Status {
    pub fn read(self) -> u32 {
        self.0
    }

    pub fn write(&mut self, value: u32) -> Result<(), Stop> {
        self.0 = value & EXISTING_BITS;
        self.check_cause()
    }

    pub fn rounding(self) -> Rounding {
        match self.0 & 3 {
            0 => Rounding::Nearest,
            1 => Rounding::Zero,
            2 => Rounding::Up,
            _ => Rounding::Down,
        }
    }

    pub fn flushes(self) -> bool {
        self.0 & FLUSH != 0
    }

    pub fn enables_underflow(self) -> bool {
        self.0 & UNDERFLOW_ENABLE != 0
    }

    pub fn condition(self) -> bool {
        self.0 & CONDITION != 0
    }

    pub fn set_condition(&mut self, condition: bool) {
        self.0 = self.0 & !CONDITION | u32::from(condition) << 23;
    }

    /// An enabled exception stops the instruction before the flags change.
    pub fn record(&mut self, exceptions: Exceptions) -> Result<(), Stop> {
        self.0 = self.0 & !CAUSE_BITS | exceptions.0 << CAUSE_SHIFT;
        self.check_cause()?;
        self.0 |= exceptions.0 << FLAGS_SHIFT;
        Ok(())
    }

    fn check_cause(self) -> Result<(), Stop> {
        let cause = self.0 >> CAUSE_SHIFT & 0x3F;
        let enables = self.0 >> ENABLES_SHIFT & 0x1F | UNIMPLEMENTED;
        if cause & enables == 0 {
            Ok(())
        } else {
            Err(Stop::Exception)
        }
    }
}

impl Value for Status {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self(bits) = self;
        section.value(bits)?;
        section.check(*bits & !EXISTING_BITS == 0, "the status of the FPU")
    }
}
