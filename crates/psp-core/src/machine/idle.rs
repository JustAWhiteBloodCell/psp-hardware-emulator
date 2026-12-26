//! Jumps over the ticks in which both CPUs only wait. See docs/design.md#idle-steps

use super::Machine;
use crate::syscon::Power;

impl Machine {
    /// Does a number of ticks that only count, and returns this number. It is not more than
    /// `limit`, and it is 0 if the next tick can do other work.
    ///
    /// An event is never a part of these ticks. `step` does it as usual.
    pub fn skip_idle(&mut self, limit: u64) -> u64 {
        if self.power != Power::On {
            return self.wait_for_power(limit);
        }
        let ticks = u64::from(self.idle_ticks()).min(limit) as u32;
        if ticks != 0 {
            let instructions = self.cpu_clock.skip_ticks(ticks);
            self.cpu.skip_idle(instructions);
            self.media_engine.skip_idle(ticks);
            self.bus.advance(ticks);
        }
        ticks.into()
    }

    fn idle_ticks(&self) -> u32 {
        // This is the usual case, so it is first.
        if !self.cpu.is_halted() || self.bus.has_change() || self.has_request() {
            return 0;
        }
        let controller = self.interrupt_controller.borrow();
        if !controller.has_lines(self.bus.interrupts()) {
            return 0;
        }
        let instructions = self.cpu.idle_instructions(controller.is_active());
        self.cpu_clock
            .ticks_with(instructions)
            .min(self.media_engine.idle_ticks())
            .min(self.bus.quiet_ticks())
    }

    /// A step must take the requests of the system registers.
    pub(super) fn has_request(&self) -> bool {
        self.system_registers.borrow().has_request()
    }
}
