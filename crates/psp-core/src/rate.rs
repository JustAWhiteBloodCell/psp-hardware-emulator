//! Changes ticks into cycles of a slower clock. See docs/hardware/timers.md#clock-rates and
//! docs/design.md#ticks

use crate::saved_state::{Section, StateError, Value};

/// A tick is the fixed unit of the time. See docs/design.md#ticks
pub const TICKS_PER_MICROSECOND: u32 = 222;
const TIMER_MHZ: u128 = 48;

/// A part of the timer clock. It keeps the remainder, so no time is lost.
#[derive(Default)]
pub struct Rate {
    pub multiplier: u32,
    pub divisor: u32,
    remainder: u128,
}

impl Rate {
    pub fn new(multiplier: u32, divisor: u32) -> Self {
        Self {
            multiplier,
            divisor,
            remainder: 0,
        }
    }

    /// The ticks until the slower clock has this number of cycles.
    pub fn ticks_until(&self, cycles: u64) -> Option<u64> {
        let speed = TIMER_MHZ * u128::from(self.multiplier);
        if self.divisor == 0 || speed == 0 {
            return None;
        }
        let needed =
            u128::from(cycles) * u128::from(TICKS_PER_MICROSECOND) * u128::from(self.divisor);
        let ticks = needed.saturating_sub(self.remainder).div_ceil(speed);
        Some(u64::try_from(ticks).unwrap_or(u64::MAX))
    }

    /// The cycles of the slower clock during these ticks. A clock with no divisor stops.
    pub fn cycles(&mut self, ticks: u32) -> u64 {
        if self.divisor == 0 {
            return 0;
        }
        let total = self.remainder + u128::from(ticks) * TIMER_MHZ * u128::from(self.multiplier);
        let divisor = u128::from(TICKS_PER_MICROSECOND) * u128::from(self.divisor);
        self.remainder = total % divisor;
        (total / divisor) as u64
    }
}

impl Value for Rate {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            multiplier,
            divisor,
            remainder,
        } = self;
        section.value(multiplier)?;
        section.value(divisor)?;
        section.value(remainder)?;
        let limit = u128::from(TICKS_PER_MICROSECOND) * u128::from(*divisor);
        section.check(
            *remainder == 0 || *remainder < limit,
            "the remainder of a clock",
        )
    }
}
