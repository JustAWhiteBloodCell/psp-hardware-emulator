//! Runs the ticks in which the two CPUs work. See docs/design.md#two-cpus-in-step

use super::Machine;
use crate::{cpu::Stop, quiet_ticks::finish_instructions};

impl Machine {
    /// Does the ticks in which the two CPUs work, in the sequence of `step`. The last tick is the
    /// one with an access to a device or with a `halt`.
    /// See docs/design.md#two-cpus-in-step
    #[inline(never)]
    pub(super) fn run_two_cpus(&mut self, tick: &mut u64, end: u64) -> Result<(), Stop> {
        if !self.is_settled || self.bus.has_change() || self.cpu.is_halted() {
            return Ok(());
        }
        let limit = u64::from(self.bus.quiet_ticks()).min(end - *tick);
        if limit == 0 || !self.media_engine.start_short_loop() {
            return Ok(());
        }
        let last = *tick + limit;
        let mut is_quiet = true;
        while is_quiet && *tick < last {
            is_quiet = self.run_short_tick()?;
            *tick += 1;
        }
        Ok(())
    }

    /// Gives `false` if the next tick must not be in the same loop.
    fn run_short_tick(&mut self) -> Result<bool, Stop> {
        self.cpu_clock.start_tick();
        finish_instructions(&mut self.cpu, &mut self.bus, &mut self.cpu_clock)?;
        if self.bus.has_change() {
            self.finish_tick()?;
            return Ok(false);
        }
        self.media_engine.start_short_tick();
        self.media_engine.finish_short_tick(&mut self.bus)?;
        if self.media_engine.is_in_tick(&self.bus) {
            self.finish_media_engine_tick()?;
            return Ok(false);
        }
        self.bus.advance(1);
        // The loops for only one CPU are faster.
        Ok(!self.cpu.is_halted() && !self.media_engine.cpu.is_halted())
    }
}
