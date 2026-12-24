//! The vector unit of the Allegrex, which is coprocessor 2. See docs/hardware/vfpu.md.

pub use crate::fpu::Action;

/// We do not know the instruction, or its result for this state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unknown;

#[derive(Default)]
pub struct Vfpu;

impl Vfpu {
    pub fn new() -> Self {
        Self
    }

    /// Runs an instruction that does not access the memory. `rt` is the value of that CPU register.
    pub fn execute(&mut self, _instruction: u32, _rt: u32) -> Result<Action, Unknown> {
        Ok(Action::Continue)
    }
}
