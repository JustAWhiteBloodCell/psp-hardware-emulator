//! Jumps over the steps in which both CPUs only wait. See docs/design.md#idle-steps

use super::{CYCLES_PER_STEP, Machine};
use crate::syscon::Power;

impl Machine {
    /// Does a number of steps that only count, and returns this number. It is not more than
    /// `limit`, and it is 0 if the next step can do other work.
    ///
    /// An event is never a part of these steps. `step` does it as usual.
    pub fn skip_idle(&mut self, limit: u64) -> u64 {
        if self.power != Power::On {
            return self.wait_for_power(limit);
        }
        let steps = u64::from(self.idle_steps()).min(limit) as u32;
        if steps != 0 {
            self.cpu.skip_idle(steps);
            self.media_engine.skip_idle(steps);
            self.bus.advance(steps * CYCLES_PER_STEP);
        }
        steps.into()
    }

    fn idle_steps(&self) -> u32 {
        // This is the usual case, so it is first.
        if !self.cpu.is_halted() || self.bus.has_change() || self.has_request() {
            return 0;
        }
        let controller = self.interrupt_controller.borrow();
        if !controller.has_lines(self.bus.interrupts()) {
            return 0;
        }
        let bus_steps = self.bus.quiet_cycles() / CYCLES_PER_STEP;
        self.cpu
            .idle_steps(controller.is_active())
            .min(self.media_engine.idle_steps())
            .min(bus_steps)
    }

    /// A step must take the requests of the system registers.
    pub(super) fn has_request(&self) -> bool {
        self.system_registers.borrow().has_request()
    }
}
