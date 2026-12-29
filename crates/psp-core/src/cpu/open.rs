//! Keeps a CPU ready for the fast part during many ticks. See docs/design.md#two-cpus-in-step

use super::{Cpu, FastMemory, code_page::CodePage};
use crate::cpu_clock::{CpuClock, Pace};

/// A CPU with the values that only `step` or a device can change. Do not keep it during one of these.
pub(crate) struct OpenCpu<'a> {
    cpu: &'a mut Cpu,
    clock: &'a mut CpuClock,
    /// The instructions before `step` must do one.
    limit: u32,
    done: u32,
    is_kernel: bool,
    page: CodePage,
    /// The memory gives a different number after each new page of code.
    next_slot: usize,
}

impl<'a> OpenCpu<'a> {
    #[inline]
    pub fn new(cpu: &'a mut Cpu, clock: &'a mut CpuClock) -> Self {
        Self {
            limit: cpu.fast_limit(),
            done: 0,
            is_kernel: cpu.cop0.is_kernel(),
            page: CodePage::NONE,
            next_slot: 0,
            cpu,
            clock,
        }
    }

    /// Does the next tick. If the result is `false`, `step` must do the next instruction, and the
    /// clock has the instructions that this tick still has.
    #[expect(
        clippy::inline_always,
        reason = "a call for each instruction makes the emulator slower"
    )]
    #[inline(always)]
    pub fn run_tick(&mut self, memory: &mut impl FastMemory) -> bool {
        self.clock.start_tick();
        while self.clock.is_in_tick() {
            if !self.run_instruction(memory) {
                return false;
            }
            self.clock.count(1);
        }
        true
    }

    #[expect(
        clippy::inline_always,
        reason = "a call for each instruction makes the emulator slower"
    )]
    #[inline(always)]
    fn run_instruction(&mut self, memory: &mut impl FastMemory) -> bool {
        if self.done == self.limit {
            return false;
        }
        // The other CPU possibly took the place of the page.
        if self.next_slot != memory.next_slot() {
            self.page = CodePage::NONE;
        }
        let next = self.cpu.run_next(memory, self.is_kernel, &mut self.page);
        self.next_slot = memory.next_slot();
        let Some(next) = next else {
            return false;
        };
        self.cpu.go_on(next);
        self.done += 1;
        true
    }

    /// The count register then has its correct value.
    #[inline]
    pub fn close(self) {
        self.cpu.cop0.skip(self.done);
    }
}
