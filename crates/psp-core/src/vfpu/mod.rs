//! The vector unit of the Allegrex, which is coprocessor 2. See docs/hardware/vfpu.md.

mod compare;
mod constants;
mod control;
mod convert;
mod dot;
mod exponent;
mod functions;
mod half;
mod lanes;
mod matrix;
mod mix;
mod moves;
mod number;
mod operations;
mod pack;
mod prefix;
mod products;
mod random;
mod register;
mod sums;

pub use crate::fpu::Action;
use crate::{
    saved_state::{Section, SectionId, StateError, StateFile, Value},
    warning::{Warning, Warnings},
};
pub use constants::immediate;
pub use prefix::{ALL_LANES, Constant, Destination, Limit, Origin, Prefixes, Source};
pub use register::{Size, Vector};

use control::Control;
use register::Registers;
use std::mem::offset_of;

/// We do not know the instruction, or its result for this state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unknown;

/// Bits 26 to 31 of the instructions.
mod opcode {
    pub const COPROCESSOR: u32 = 0x12;
    pub const VECTORS_1: u32 = 0x18;
    pub const VECTORS_2: u32 = 0x19;
    pub const VECTORS_3: u32 = 0x1B;
    pub const VECTOR: u32 = 0x34;
    pub const PREFIX: u32 = 0x37;
    pub const MATRIX: u32 = 0x3C;
    pub const WAIT: u32 = 0x3F;
}

const VNOP: u32 = 0xFFFF_0000;
const VSYNC: u32 = 0xFFFF_0320;
const VFLUSH: u32 = 0xFFFF_040D;

const WARNINGS: SectionId = SectionId {
    name: "VFPU warnings",
    version: 1,
};

/// Machine code uses the registers by their places.
#[repr(C)]
pub struct Vfpu {
    registers: Registers,
    control: Control,
    warnings: Warnings,
}

impl Default for Vfpu {
    fn default() -> Self {
        Self {
            registers: Registers::default(),
            control: Control::default(),
            warnings: Warnings::new("VFPU"),
        }
    }
}

impl Vfpu {
    /// The place of the registers in bytes, for machine code. See `Vector::places`.
    pub const REGISTERS: usize = offset_of!(Self, registers);
    /// The places of the bits of `Source` S and T, and of `Destination`.
    pub const PREFIXES: [usize; 3] = [
        offset_of!(Self, control.prefixes.s),
        offset_of!(Self, control.prefixes.t),
        offset_of!(Self, control.prefixes.d),
    ];

    pub fn new() -> Self {
        Self::default()
    }

    pub fn warnings(&self) -> &[Warning] {
        self.warnings.list()
    }

    /// An old state does not have this section.
    pub fn state_of_warnings(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        if file.is_without(WARNINGS) {
            return Ok(());
        }
        file.section(WARNINGS, |section| section.value(&mut self.warnings))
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
            opcode::COPROCESSOR => return self.coprocessor_instruction(instruction, rt),
            opcode::VECTORS_1 | opcode::VECTORS_2 | opcode::VECTORS_3 => {
                self.with_two_operands(instruction)?;
            }
            opcode::VECTOR => self.with_one_operand(instruction)?,
            opcode::PREFIX => self.prefix_instruction(instruction)?,
            opcode::MATRIX => self.matrix_instruction(instruction)?,
            // Each instruction is complete immediately, so there is nothing to wait for.
            opcode::WAIT if matches!(instruction, VNOP | VSYNC | VFLUSH) => {}
            _ => return Err(Unknown),
        }
        Ok(Action::Continue)
    }

    /// The same as `execute`, but an instruction that is not known changes nothing.
    pub fn try_execute(&mut self, instruction: u32, rt: u32) -> Option<Action> {
        let prefixes = self.control.prefixes;
        let result = self.execute(instruction, rt);
        if result.is_err() {
            // Registers can also change before this, but a second attempt writes the same values.
            self.control.prefixes = prefixes;
        }
        result.ok()
    }

    /// Each instruction that calculates uses the prefixes one time.
    fn take_prefixes(&mut self) -> Prefixes {
        std::mem::take(&mut self.control.prefixes)
    }
}

impl Value for Vfpu {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            registers,
            control,
            // They have their own section.
            warnings: _,
        } = self;
        section.value(registers)?;
        section.value(control)
    }
}
