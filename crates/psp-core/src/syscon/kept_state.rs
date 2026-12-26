//! The data that syscon keeps while the console is off. See docs/formats/syscon-state.md

use super::clock::{CYCLES_PER_HALF_SECOND, NO_ALARM};
use crate::{
    rate::TICKS_PER_MICROSECOND,
    saved_state::{Section, StateError, Value},
};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptState {
    pub(super) half_seconds: u32,
    /// The part of the present half second.
    pub(super) cycles: u32,
    pub(super) alarm: u32,
    pub(super) scratchpad: [u8; 32],
}

/// See docs/hardware/syscon.md#emulation
impl Default for KeptState {
    fn default() -> Self {
        Self {
            half_seconds: 0,
            cycles: 0,
            alarm: NO_ALARM,
            scratchpad: [0; 32],
        }
    }
}

impl KeptState {
    /// The clock continues while the console is off.
    pub fn add_time(&mut self, time: Duration) {
        let cycles = u128::from(self.cycles) + time.as_micros() * u128::from(TICKS_PER_MICROSECOND);
        let period = u128::from(CYCLES_PER_HALF_SECOND);
        self.half_seconds = self.half_seconds.wrapping_add((cycles / period) as u32);
        self.cycles = (cycles % period) as u32;
    }
}

impl Value for KeptState {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            half_seconds,
            cycles,
            alarm,
            scratchpad,
        } = self;
        section.value(half_seconds)?;
        section.value(cycles)?;
        section.check(*cycles < CYCLES_PER_HALF_SECOND, "a part of a half second")?;
        section.value(alarm)?;
        section.bytes(scratchpad)
    }
}
