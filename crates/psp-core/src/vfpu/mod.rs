//! The vector unit of the Allegrex, which is coprocessor 2. See docs/hardware/vfpu.md.

mod control;
mod moves;
mod prefix;
mod register;

pub use crate::fpu::Action;
pub use register::{Size, Vector};

use control::Control;
use register::Registers;

/// We do not know the instruction, or its result for this state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unknown;

/// Bits 26 to 31 of the instructions.
mod opcode {
    pub const MOVE: u32 = 0x12;
    pub const VECTOR: u32 = 0x34;
    pub const PREFIX: u32 = 0x37;
    pub const MATRIX: u32 = 0x3C;
    pub const WAIT: u32 = 0x3F;
}

const VNOP: u32 = 0xFFFF_0000;
const VSYNC: u32 = 0xFFFF_0320;
const VFLUSH: u32 = 0xFFFF_040D;

#[derive(Default)]
pub struct Vfpu {
    registers: Registers,
    control: Control,
}

impl Vfpu {
    pub fn new() -> Self {
        Self::default()
    }

    /// The lanes that the vector does not have are 0.
    pub fn read(&self, vector: Vector) -> [u32; 4] {
        self.registers.read(vector)
    }

    /// Changes only the lanes that have a value. The prefixes have no effect.
    pub fn write(&mut self, vector: Vector, values: [Option<u32>; 4]) {
        self.registers.write(vector, values);
    }

    /// Runs an instruction that does not access the memory. `rt` is the value of that CPU register.
    pub fn execute(&mut self, instruction: u32, rt: u32) -> Result<Action, Unknown> {
        match instruction >> 26 {
            opcode::MOVE => return self.move_cpu_register(instruction, rt),
            opcode::VECTOR => self.move_vector(instruction)?,
            opcode::PREFIX => self.set_prefix(instruction)?,
            opcode::MATRIX => self.move_matrix(instruction)?,
            // Each instruction is complete immediately, so there is nothing to wait for.
            opcode::WAIT if matches!(instruction, VNOP | VSYNC | VFLUSH) => {}
            _ => return Err(Unknown),
        }
        Ok(Action::Continue)
    }
}
