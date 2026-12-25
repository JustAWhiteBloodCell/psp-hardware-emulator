//! Runs the main CPU while no other part has work. See docs/design.md#quiet-steps

use super::{CYCLES_PER_STEP, Machine};
use crate::cpu::Stop;

impl Machine {
    /// Does the steps from `step` to `end`. After a stop, `step` is the number of the step that
    /// did not end.
    pub fn run(&mut self, step: &mut u64, end: u64) -> Result<(), Stop> {
        while *step < end {
            *step += self.skip_idle(end - *step);
            self.run_quiet(step, end)?;
            if *step < end {
                self.step()?;
                *step += 1;
            }
        }
        Ok(())
    }

    /// Does the steps in which only the main CPU has work.
    fn run_quiet(&mut self, step: &mut u64, end: u64) -> Result<(), Stop> {
        let limit = u64::from(self.quiet_steps()).min(end - *step) as u32;
        if limit == 0 {
            return Ok(());
        }
        let mut done = 0;
        let mut result = Ok(());
        while done < limit && !self.cpu.is_halted() {
            let fast = self.cpu.run_fast(&mut self.bus.memory, limit - done);
            if fast != 0 {
                self.bus.advance(fast * CYCLES_PER_STEP);
                done += fast;
                continue;
            }
            result = self.cpu.step(&mut self.bus);
            if self.bus.has_change() || result.is_err() {
                break;
            }
            self.bus.advance(CYCLES_PER_STEP);
            done += 1;
        }
        self.media_engine.skip_quiet(done);
        *step += u64::from(done);
        result?;
        // The access to a device can give work to each part, so this step ends as usual.
        if self.bus.has_change() {
            self.finish_step()?;
            *step += 1;
        }
        Ok(())
    }

    /// The steps before the next work of a part that is not the main CPU.
    fn quiet_steps(&self) -> u32 {
        if !self.is_settled || self.bus.has_change() {
            return 0;
        }
        let bus_steps = self.bus.quiet_cycles() / CYCLES_PER_STEP;
        self.media_engine.quiet_steps().min(bus_steps)
    }
}
