//! Runs the CPUs while no other part has work. See docs/design.md#quiet-steps

use super::Machine;
use crate::{
    cpu::Stop,
    cpu_clock::UsualClock,
    quiet_ticks::{run_one_tick, run_ticks},
};

impl Machine {
    /// Does the ticks from `tick` to `end`. After a stop, `tick` is the number of the tick that
    /// did not end.
    pub fn run(&mut self, tick: &mut u64, end: u64) -> Result<(), Stop> {
        while *tick < end {
            *tick += self.skip_idle(end - *tick);
            self.run_quiet(tick, end)?;
            self.run_media_engine(tick, end)?;
            self.run_two_cpus(tick, end)?;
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

    /// Does the ticks in which only the Media Engine has work, because the main CPU is halted.
    fn run_media_engine(&mut self, tick: &mut u64, end: u64) -> Result<(), Stop> {
        let limit = u64::from(self.halted_ticks()).min(end - *tick) as u32;
        if limit == 0 {
            return Ok(());
        }
        let Some((done, result)) = self.media_engine.run_quiet(&mut self.bus, limit) else {
            return Ok(());
        };
        *tick += u64::from(done);
        let is_in_tick = result.is_err() || self.media_engine.is_in_tick(&self.bus);
        // The main CPU is before the Media Engine in each tick.
        let halted = done + u32::from(is_in_tick);
        self.cpu.skip_idle(self.cpu_clock.skip_ticks(halted));
        result?;
        if is_in_tick {
            self.finish_media_engine_tick()?;
            *tick += 1;
        }
        Ok(())
    }

    /// The main CPU did its part of this tick.
    fn finish_media_engine_tick(&mut self) -> Result<(), Stop> {
        self.media_engine.finish_tick(&mut self.bus)?;
        self.bus.advance(1);
        self.handle_change()
    }

    /// Does the ticks in which the two CPUs work, in the sequence of `step`. The last tick is the
    /// one with an access to a device or with a `halt`.
    /// See docs/design.md#two-cpus-in-step
    #[inline(never)]
    fn run_two_cpus(&mut self, tick: &mut u64, end: u64) -> Result<(), Stop> {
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
        run_one_tick(&mut self.cpu, &mut self.bus, &mut self.cpu_clock)?;
        if self.bus.has_change() {
            self.finish_tick()?;
            return Ok(false);
        }
        self.media_engine.run_short_tick(&mut self.bus)?;
        if self.media_engine.is_in_tick(&self.bus) {
            self.finish_media_engine_tick()?;
            return Ok(false);
        }
        self.bus.advance(1);
        // The loops for only one CPU are faster.
        Ok(!self.cpu.is_halted() && !self.media_engine.cpu.is_halted())
    }

    /// The ticks before the main CPU can continue after a `halt`, and before the next event.
    fn halted_ticks(&self) -> u32 {
        if !self.cpu.is_halted() || !self.is_settled || self.bus.has_change() {
            return 0;
        }
        let instructions = self.cpu.idle_instructions(self.is_interrupt_active());
        self.cpu_clock
            .ticks_with(instructions)
            .min(self.bus.quiet_ticks())
    }

    /// The ticks before the next work of a part that is not the main CPU.
    fn quiet_ticks(&self) -> u32 {
        if !self.is_settled || self.bus.has_change() {
            return 0;
        }
        self.media_engine.quiet_ticks().min(self.bus.quiet_ticks())
    }
}
