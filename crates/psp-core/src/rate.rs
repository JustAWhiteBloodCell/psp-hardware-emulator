//! Changes CPU cycles into cycles of a slower clock. See docs/hardware/timers.md#clock-rates.

const CPU_MHZ: u128 = 222;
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

    /// The cycles of the slower clock during these CPU cycles. A clock with no divisor stops.
    pub fn cycles(&mut self, cpu_cycles: u32) -> u64 {
        if self.divisor == 0 {
            return 0;
        }
        let total =
            self.remainder + u128::from(cpu_cycles) * TIMER_MHZ * u128::from(self.multiplier);
        let divisor = CPU_MHZ * u128::from(self.divisor);
        self.remainder = total % divisor;
        (total / divisor) as u64
    }
}
