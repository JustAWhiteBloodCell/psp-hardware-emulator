//! The Allegrex CPU. See docs/hardware/cpu.md.

mod instruction;
mod stop;

pub use instruction::Instruction;
pub use stop::{Exception, Stop, StopCause};

use crate::{address::VirtAddr, bus::Bus};

const RESET_VECTOR: VirtAddr = VirtAddr(0xBFC0_0000);

pub struct Cpu {
    pc: VirtAddr,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        Self { pc: RESET_VECTOR }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn pc(&self) -> VirtAddr {
        self.pc
    }

    pub fn set_pc(&mut self, pc: VirtAddr) {
        self.pc = pc;
    }

    pub fn register(&self, _number: usize) -> u32 {
        0
    }

    pub fn set_register(&mut self, _number: usize, _value: u32) {}

    /// Runs one instruction.
    pub fn step(&mut self, _bus: &mut Bus) -> Result<(), Stop> {
        Err(Stop {
            pc: self.pc,
            cause: StopCause::Unknown(Instruction(0)),
        })
    }
}
