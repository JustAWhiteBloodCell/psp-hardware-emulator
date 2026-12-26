//! The clock of syscon, which operates while the console is off.
//! See docs/hardware/syscon.md#clock-and-alarm.

use super::KeptState;
use crate::rate::TICKS_PER_MICROSECOND;
use crate::saved_state::{Section, StateError, Value};
use crate::warning::{Warning, Warnings};

pub(super) const CYCLES_PER_HALF_SECOND: u32 = TICKS_PER_MICROSECOND * 500_000;
pub(super) const NO_ALARM: u32 = u32::MAX;

pub(super) struct Clock {
    half_seconds: u32,
    /// The part of the present half second.
    cycles: u32,
    alarm: u32,
    warnings: Warnings,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            half_seconds: 0,
            cycles: 0,
            alarm: NO_ALARM,
            warnings: Warnings::new("syscon"),
        }
    }
}

impl Clock {
    pub(super) fn kept_state(&self, scratchpad: [u8; 32]) -> KeptState {
        KeptState {
            half_seconds: self.half_seconds,
            cycles: self.cycles,
            alarm: self.alarm,
            scratchpad,
        }
    }

    pub(super) fn restore(&mut self, state: &KeptState) {
        self.half_seconds = state.half_seconds;
        self.cycles = state.cycles;
        self.set_alarm(state.alarm);
    }

    pub(super) fn half_seconds(&self) -> u32 {
        self.half_seconds
    }

    pub(super) fn set(&mut self, half_seconds: u32) {
        self.half_seconds = half_seconds;
        self.cycles = 0;
    }

    pub(super) fn alarm(&self) -> u32 {
        self.alarm
    }

    pub(super) fn set_alarm(&mut self, half_seconds: u32) {
        self.alarm = half_seconds;
        if half_seconds != NO_ALARM {
            self.warnings
                .add("the alarm does not ring at", half_seconds);
        }
    }

    pub(super) fn advance(&mut self, cycles: u32) {
        let cycles = u64::from(self.cycles) + u64::from(cycles);
        let period = u64::from(CYCLES_PER_HALF_SECOND);
        self.half_seconds = self.half_seconds.wrapping_add((cycles / period) as u32);
        self.cycles = (cycles % period) as u32;
    }

    /// The clock keeps the warnings of the full chip.
    pub(super) fn warn(&mut self, what: &'static str, value: u32) {
        self.warnings.add(what, value);
    }

    pub(super) fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }
}

impl Value for Clock {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            half_seconds,
            cycles,
            alarm,
            warnings,
        } = self;
        section.value(half_seconds)?;
        section.value(cycles)?;
        section.value(alarm)?;
        section.value(warnings)
    }
}
