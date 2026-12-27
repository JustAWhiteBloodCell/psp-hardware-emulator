//! Runs one CPU while no other part has work. See docs/design.md#quiet-steps

use super::Machine;
use crate::{cpu::Stop, cpu_clock::UsualClock, quiet_ticks::run_ticks};

impl Machine {
    /// Does the ticks from `tick` to `end`. After a stop, `tick` is the number of the tick that
    /// did not end.
    pub fn run(&mut self, tick: &mut u64, end: u64) -> Result<(), Stop> {
        while *tick < end {
            *tick += self.skip_idle(end - *tick);
            self.run_quiet(tick, end)?;
            if *tick < end {
                self.step()?;
                *tick += 1;
            }
        }
        Ok(())
    }

    /// Does the ticks in which only the main CPU has work.
    fn run_quiet(&mut self, tick: &mut u64, end: u64) -> Result<(), Stop> {
        let limit = u64::from(self.quiet_ticks()).min(end - *tick) as u32;
        if limit == 0 {
            return Ok(());
        }
        let (cpu, bus) = (&mut self.cpu, &mut self.bus);
        let (done, result) = if self.cpu_clock.is_usual() {
            run_ticks(cpu, bus, &mut UsualClock, limit)
        } else {
            run_ticks(cpu, bus, &mut self.cpu_clock, limit)
        };
        self.media_engine.skip_quiet(done);
        *tick += u64::from(done);
        result?;
        // The access to a device can give work to each part, so this tick ends as usual.
        if self.bus.has_change() || self.cpu_clock.is_in_tick() {
            self.finish_tick()?;
            *tick += 1;
        }
        Ok(())
    }

    /// The ticks before the next work of a part that is not the main CPU.
    fn quiet_ticks(&self) -> u32 {
        if !self.is_settled || self.bus.has_change() {
            return 0;
        }
        self.media_engine.quiet_ticks().min(self.bus.quiet_ticks())
    }
}
