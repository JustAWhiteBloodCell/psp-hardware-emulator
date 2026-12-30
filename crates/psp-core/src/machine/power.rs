//! The sleep, the power-off and the reset by syscon. See docs/design.md#sleep,
//! docs/design.md#power-off and docs/design.md#reset-by-syscon

use super::Machine;
use crate::{fault::Fault, syscon::Power, warning::Warning};

/// One jump. The clock of syscon gets its ticks as a number of 32 bits.
const LONGEST_JUMP: u64 = 1 << 24;

impl Machine {
    /// Makes all parts new, but not the ones in `Kept`. Syscon tells if they lose their power.
    pub(super) fn stop_main_chip(&mut self) -> Result<(), Fault> {
        // The renderer stays, and it must not keep pixels for the new memory.
        self.bus.write_back()?;
        self.bus.catch_up();
        let warnings = self.part_warnings();
        let is_reset = self.kept.syscon.borrow_mut().take_reset();
        if is_reset {
            self.kept.reset_main_chip()?;
        } else {
            self.kept.lose_power()?;
        }
        let new = Self::with_parts(self.kept.clone());
        let mut old = std::mem::replace(self, new);
        // Its new memory tells that all machine code is old.
        if let Some(translator) = old.cpu.take_translator() {
            self.cpu.set_translator(translator);
        }
        self.check_events(old.bus.checks_events());
        self.power = self.kept.syscon.borrow().power();
        if self.power != Power::Off {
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

    /// Does ticks without power, and returns their number. They move only the clock of syscon.
    pub(super) fn wait_for_power(&mut self, limit: u64) -> u64 {
        let ticks = limit.min(LONGEST_JUMP);
        self.kept.syscon.borrow_mut().advance_clock(ticks as u32);
        ticks
    }
}
