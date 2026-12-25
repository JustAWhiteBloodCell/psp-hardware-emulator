//! The sleep and the power-off. See docs/design.md#sleep and docs/design.md#power-off

use super::{CYCLES_PER_STEP, Machine};
use crate::{fault::Fault, syscon::Power, warning::Warning};

/// One jump. The clock of syscon gets its cycles as a number of 32 bits.
const LONGEST_JUMP: u64 = 1 << 24;

impl Machine {
    /// Makes all parts new, but not the ones in `Kept`.
    pub(super) fn lose_power(&mut self) -> Result<(), Fault> {
        // The renderer can have pixels of the main RAM.
        self.bus.write_back()?;
        self.bus.catch_up();
        let warnings = self.part_warnings();
        self.kept.lose_power()?;
        let new = Self::with_parts(self.kept.clone());
        let mut old = std::mem::replace(self, new);
        self.check_events(old.bus.checks_events());
        self.power = self.kept.syscon.borrow().power();
        if self.power == Power::Asleep {
            self.bus.memory.take_main_ram(&mut old.bus.memory);
        }
        self.keep_report(old, &warnings);
        Ok(())
    }

    /// The program shows the text and the warnings at the end of the run.
    fn keep_report(&mut self, mut old: Self, warnings: &[Warning]) {
        let text = old.take_debug_text();
        self.debug_uart.borrow_mut().put_output(text);
        self.earlier_warnings = old.earlier_warnings;
        // A kept part still has its warnings.
        let kept = self.part_warnings();
        for warning in warnings.iter().filter(|warning| !kept.contains(warning)) {
            self.earlier_warnings.add_earlier(warning);
        }
    }

    /// Does steps without power, and returns their number. They move only the clock of syscon.
    pub(super) fn wait_for_power(&mut self, limit: u64) -> u64 {
        let steps = limit.min(LONGEST_JUMP);
        let cycles = steps as u32 * CYCLES_PER_STEP;
        self.kept.syscon.borrow_mut().advance_clock(cycles);
        steps
    }
}
