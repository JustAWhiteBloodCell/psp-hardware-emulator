//! The short loops for the ticks in which only the CPUs have work. See docs/design.md#quiet-steps

use crate::{
    access::Access,
    bus::Bus,
    cpu::{Cpu, Stop},
    cpu_clock::{CpuClock, Pace},
};

/// What the loop needs from the memory and the devices of its CPU.
pub(crate) trait QuietBus: Access {
    /// See `Cpu::run_fast`.
    fn run_fast(&mut self, cpu: &mut Cpu, limit: u32) -> u32;
    fn advance(&mut self, ticks: u32);
    /// The CPU used a device, so the tick must end as usual.
    fn has_change(&self) -> bool;
}

impl QuietBus for Bus {
    fn run_fast(&mut self, cpu: &mut Cpu, limit: u32) -> u32 {
        if cpu.has_translator() {
            cpu.run_translated(&mut self.memory, limit)
        } else {
            cpu.run_fast(&mut self.memory, limit)
        }
    }

    fn advance(&mut self, ticks: u32) {
        Self::advance(self, ticks);
    }

    fn has_change(&self) -> bool {
        Self::has_change(self)
    }
}

/// Gives the number of complete ticks. It ends early after an access to a device, after `halt` and
/// after a stop.
pub(crate) fn run_ticks(
    cpu: &mut Cpu,
    bus: &mut impl QuietBus,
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
        let fast = bus.run_fast(cpu, instructions);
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

/// Does the instructions that the present tick of one CPU still has. It ends early after an access
/// to a device and after a stop. The clock then possibly still has instructions for this tick.
pub(crate) fn finish_instructions(
    cpu: &mut Cpu,
    bus: &mut impl QuietBus,
    clock: &mut CpuClock,
) -> Result<(), Stop> {
    while clock.is_in_tick() && !bus.has_change() {
        let mut done = bus.run_fast(cpu, clock.in_tick());
        if done == 0 {
            cpu.step(bus)?;
            done = 1;
        }
        clock.count(done);
    }
    Ok(())
}
