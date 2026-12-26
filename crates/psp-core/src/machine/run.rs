//! Runs the main CPU while no other part has work. See docs/design.md#quiet-steps

use super::Machine;
use crate::{
    bus::Bus,
    cpu::{Cpu, Stop},
    cpu_clock::{Pace, UsualClock},
};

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

/// Gives the number of complete ticks. It ends early after an access to a device, after `halt` and
/// after a stop.
fn run_ticks(
    cpu: &mut Cpu,
    bus: &mut Bus,
    clock: &mut impl Pace,
    limit: u32,
) -> (u32, Result<(), Stop>) {
    let mut done = 0;
    while done < limit && !cpu.is_halted() {
        let instructions = clock.instructions_in(limit - done);
        if instructions == 0 {
            clock.skip_empty(limit - done);
            bus.advance(limit - done);
            return (limit, Ok(()));
        }
        let fast = cpu.run_fast(&mut bus.memory, instructions);
        if fast != 0 {
            let ticks = clock.count(fast);
            bus.advance(ticks);
            done += ticks;
            continue;
        }
        // The access of this instruction must be at the correct time.
        let empty = clock.go_to_instruction();
        bus.advance(empty);
        done += empty;
        if let Err(stop) = cpu.step(bus) {
            return (done, Err(stop));
        }
        let ticks = clock.count(1);
        if bus.has_change() {
            break;
        }
        bus.advance(ticks);
        done += ticks;
    }
    (done, Ok(()))
}
