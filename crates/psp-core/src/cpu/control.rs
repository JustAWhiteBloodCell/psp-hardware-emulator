use super::Cpu;
use crate::address::VirtAddr;

/// What an instruction decides about the instructions after it.
/// See docs/hardware/cpu.md#a-branch-in-a-delay-slot
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Next,
    /// A branch that is not taken. The next instruction is its delay slot.
    NotTaken,
    /// A likely branch that is not taken. The next instruction has no effect.
    Skip,
    Branch(VirtAddr),
    Jump(VirtAddr),
    /// The end of an exception. It has no delay slot.
    Return(VirtAddr),
}

impl Cpu {
    pub(super) fn continue_with(&mut self, next: Control) {
        use Control::{Branch, Jump, Next, NotTaken, Return, Skip};
        let target = match (self.slot, next) {
            (_, Return(target)) => Some(target),
            (Branch(outer), Jump(_)) => Some(outer),
            (Branch(_) | Jump(_), Branch(inner) | Jump(inner)) => Some(inner),
            (Branch(outer) | Jump(outer), Next | NotTaken | Skip) => Some(outer),
            (Next | NotTaken | Skip | Return(_), _) => None,
        };
        if let Some(target) = target {
            self.set_pc(target);
        } else {
            self.pc = VirtAddr(self.pc.0.wrapping_add(4));
            self.slot = next;
        }
    }

    /// The address that a jump or branch with link writes.
    pub(super) fn return_address(&self) -> u32 {
        use Control::{Branch, Jump, Next, NotTaken, Return, Skip};
        match self.slot {
            Jump(target) => target.0,
            Next | NotTaken | Skip | Branch(_) | Return(_) => self.pc.0.wrapping_add(8),
        }
    }
}
