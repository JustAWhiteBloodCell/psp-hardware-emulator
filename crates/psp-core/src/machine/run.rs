//! Runs the main CPU while no other part has work. See docs/design.md#quiet-steps

use super::Machine;
use crate::cpu::Stop;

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
        let mut done = 0;
        let mut result = Ok(());
        while done < limit && !self.cpu.is_halted() {
            let fast = self.cpu.run_fast(&mut self.bus.memory, limit - done);
            if fast != 0 {
                self.bus.advance(fast);
                done += fast;
                continue;
            }
            result = self.cpu.step(&mut self.bus);
            if self.bus.has_change() || result.is_err() {
                break;
            }
            self.bus.advance(1);
            done += 1;
        }
        self.media_engine.skip_quiet(done);
        *tick += u64::from(done);
        result?;
        // The access to a device can give work to each part, so this tick ends as usual.
        if self.bus.has_change() {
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
