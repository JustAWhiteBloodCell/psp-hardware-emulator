//! The ticks in which only the Media Engine has work. See docs/design.md#quiet-steps

use super::{MediaEngine, View};
use crate::{
    bus::Bus,
    cpu::{Cpu, OpenCpu, Stop},
    cpu_clock::{CpuClock, UsualClock},
    quiet_ticks::{finish_instructions, run_ticks},
    system_registers::MediaEngineState,
};

impl MediaEngine {
    /// Gives the number of complete ticks, or nothing if `step` must do the next tick. It ends
    /// early after an access to a device, after `halt` and after a stop. The present tick is then
    /// possibly not complete. See `is_in_tick`.
    pub(crate) fn run_quiet(
        &mut self,
        shared: &mut Bus,
        limit: u32,
    ) -> Option<(u32, Result<(), Stop>)> {
        if !self.start_short_loop() {
            return None;
        }
        let (cpu, clock) = (&mut self.cpu, &mut self.speed.clock);
        let view = &mut View::new(&mut self.private, shared);
        Some(if clock.is_usual() {
            run_ticks(cpu, view, &mut UsualClock, limit)
        } else {
            run_ticks(cpu, view, clock, limit)
        })
    }

    /// Tells if the next ticks need no look at the state, the lines and the private devices. This
    /// is so until an access to a device.
    pub(crate) fn start_short_loop(&mut self) -> bool {
        let is_working = self.state() == MediaEngineState::Running && !self.cpu.is_halted();
        if !is_working || self.private.has_change() || self.private.quiet_ticks() == 0 {
            return false;
        }
        let Some(signal) = self.settled_signal() else {
            return false;
        };
        self.cpu.set_interrupt(signal);
        self.is_in_reset = false;
        true
    }

    /// Does ticks in which the two CPUs only need the fast part, and gives their number. If it is
    /// not `limit`, one CPU needs `step`. This CPU is in the next tick, and the ones after it are not.
    pub(crate) fn run_open(
        &mut self,
        main: &mut Cpu,
        clock: &mut CpuClock,
        shared: &mut Bus,
        limit: u32,
    ) -> u32 {
        let mut main = OpenCpu::new(main, clock);
        let mut own = OpenCpu::new(&mut self.cpu, &mut self.speed.clock);
        let mut done = 0;
        while done < limit
            && main.run_tick(&mut shared.memory)
            && own.run_tick(&mut View::new(&mut self.private, shared))
        {
            done += 1;
        }
        main.close();
        own.close();
        shared.advance(done);
        done
    }

    /// Starts the next tick in a short loop.
    pub(crate) fn start_short_tick(&mut self) {
        self.speed.clock.start_tick();
    }

    /// Does the instructions that this tick still has. See `is_in_tick`.
    pub(crate) fn finish_short_tick(&mut self, shared: &mut Bus) -> Result<(), Stop> {
        let view = &mut View::new(&mut self.private, shared);
        finish_instructions(&mut self.cpu, view, &mut self.speed.clock)
    }

    /// Tells if `finish_tick` must do the remaining work of this tick.
    pub(crate) fn is_in_tick(&self, shared: &Bus) -> bool {
        self.speed.clock.is_in_tick() || self.private.has_change() || shared.has_change()
    }

    pub(crate) fn finish_tick(&mut self, shared: &mut Bus) -> Result<(), Stop> {
        self.run_private_devices(shared)?;
        self.run_instructions(shared)?;
        self.find_quiet_ticks();
        Ok(())
    }
}
