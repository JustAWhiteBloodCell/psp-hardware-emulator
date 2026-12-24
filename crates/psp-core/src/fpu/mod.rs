//! The FPU of the Allegrex, which is coprocessor 1. See docs/hardware/fpu.md.

/// What the CPU must do after an instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    /// Write this value to the CPU register `rt`.
    WriteCpuRegister(u32),
    Branch {
        taken: bool,
        likely: bool,
    },
}

/// The instruction is not complete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Unknown,
    /// The CPU must start its floating point exception.
    Exception,
}

#[derive(Default)]
pub struct Fpu {}

impl Fpu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, _number: usize) -> u32 {
        0
    }

    pub fn set_register(&mut self, _number: usize, _bits: u32) {}

    /// Runs an instruction with the opcode 0x11. `rt` is the value of that CPU register.
    pub fn execute(&mut self, _instruction: u32, _rt: u32) -> Result<Action, Stop> {
        Ok(Action::Continue)
    }
}
