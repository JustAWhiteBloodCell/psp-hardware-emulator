//! The FPU of the Allegrex, which is coprocessor 1. See docs/hardware/fpu.md.

pub(crate) mod arithmetic;
mod compare;
mod control;
pub(crate) mod convert;
pub(crate) mod float;

use crate::saved_state::{Section, StateError, Value};
use arithmetic::{add, divide, multiply, square_root, subtract};
use control::{Exceptions, Status};
use convert::{from_integer, to_integer};
use float::{Computed, Format, Rounding, SIGN, is_signaling};
use std::mem::offset_of;

const REVISION: u32 = 0x3351;
const REVISION_REGISTER: usize = 0;
const STATUS_REGISTER: usize = 31;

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

/// The registers hold bits, because an integer and a number use the same registers. Machine code
/// uses them by their places.
#[derive(Default)]
#[repr(C)]
pub struct Fpu {
    registers: [u32; 32],
    status: Status,
}

impl Fpu {
    /// The places in bytes, for machine code.
    pub const REGISTERS: usize = offset_of!(Self, registers);
    pub const STATUS: usize = offset_of!(Self, status);

    pub fn new() -> Self {
        Self::default()
    }

    /// The control and status register. See docs/hardware/fpu.md#control-registers
    pub fn status(&self) -> u32 {
        self.status.read()
    }

    pub fn register(&self, number: usize) -> u32 {
        self.registers[number]
    }

    pub fn set_register(&mut self, number: usize, bits: u32) {
        self.registers[number] = bits;
    }

    /// Runs an instruction with the opcode 0x11. `rt` is the value of that CPU register.
    pub fn execute(&mut self, instruction: u32, rt: u32) -> Result<Action, Stop> {
        let fs = field(instruction, 11);
        match field(instruction, 21) {
            0x00 => return Ok(Action::WriteCpuRegister(self.registers[fs])),
            0x02 => return self.read_control(fs).map(Action::WriteCpuRegister),
            0x04 => self.registers[fs] = rt,
            0x06 => self.write_control(fs, rt)?,
            0x08 => return self.branch(field(instruction, 16)),
            0x10 => self.execute_single(instruction)?,
            0x14 => self.execute_word(instruction)?,
            _ => return Err(Stop::Unknown),
        }
        Ok(Action::Continue)
    }

    /// The same as `execute`, but an instruction that is not complete changes nothing.
    pub fn try_execute(&mut self, instruction: u32, rt: u32) -> Option<Action> {
        let status = self.status;
        let result = self.execute(instruction, rt);
        if result.is_err() {
            self.status = status;
        }
        result.ok()
    }

    fn read_control(&self, number: usize) -> Result<u32, Stop> {
        match number {
            REVISION_REGISTER => Ok(REVISION),
            25..=28 => Ok(0),
            STATUS_REGISTER => Ok(self.status.read()),
            _ => Err(Stop::Unknown),
        }
    }

    fn write_control(&mut self, number: usize, value: u32) -> Result<(), Stop> {
        match number {
            REVISION_REGISTER => Ok(()),
            STATUS_REGISTER => self.status.write(value),
            _ => Err(Stop::Unknown),
        }
    }

    fn branch(&self, branch_type: usize) -> Result<Action, Stop> {
        if branch_type > 3 {
            return Err(Stop::Unknown);
        }
        let wanted = branch_type & 1 == 1;
        Ok(Action::Branch {
            taken: self.status.condition() == wanted,
            likely: branch_type & 2 != 0,
        })
    }

    fn execute_single(&mut self, instruction: u32) -> Result<(), Stop> {
        let a = self.registers[field(instruction, 11)];
        let b = self.registers[field(instruction, 16)];
        let format = self.format();
        let computed = match instruction & 0x3F {
            0x00 => add(a, b, format),
            0x01 => subtract(a, b, format),
            0x02 => multiply(a, b, format),
            0x03 => divide(a, b, format),
            0x04 => square_root(a, format),
            0x05 => change_sign(a, a & !SIGN),
            0x06 => {
                self.set_destination(instruction, a);
                return Ok(());
            }
            0x07 => change_sign(a, a ^ SIGN),
            0x0C => to_integer(a, Rounding::Nearest),
            0x0D => to_integer(a, Rounding::Zero),
            0x0E => to_integer(a, Rounding::Up),
            0x0F => to_integer(a, Rounding::Down),
            0x24 => to_integer(a, format.rounding),
            function @ 0x30..=0x3F => return self.compare(a, b, function & 0xF),
            _ => return Err(Stop::Unknown),
        };
        self.complete(instruction, computed)
    }

    fn execute_word(&mut self, instruction: u32) -> Result<(), Stop> {
        const CONVERT_TO_SINGLE: u32 = 0x20;
        if instruction & 0x3F != CONVERT_TO_SINGLE {
            return Err(Stop::Unknown);
        }
        let integer = self.registers[field(instruction, 11)];
        self.complete(instruction, from_integer(integer, self.format()))
    }

    fn format(&self) -> Format {
        Format {
            rounding: self.status.rounding(),
            flush: self.status.flushes(),
            underflow_enabled: self.status.enables_underflow(),
        }
    }

    fn compare(&mut self, a: u32, b: u32, predicate: u32) -> Result<(), Stop> {
        let (condition, exceptions) = compare::compare(a, b, predicate);
        self.status.record(exceptions)?;
        self.status.set_condition(condition);
        Ok(())
    }

    fn complete(&mut self, instruction: u32, (bits, exceptions): Computed) -> Result<(), Stop> {
        self.status.record(exceptions)?;
        self.set_destination(instruction, bits);
        Ok(())
    }

    fn set_destination(&mut self, instruction: u32, bits: u32) {
        self.registers[field(instruction, 6)] = bits;
    }
}

fn change_sign(operand: u32, result: u32) -> Computed {
    (result, Exceptions::INVALID.when(is_signaling(operand)))
}

fn field(instruction: u32, first_bit: u32) -> usize {
    (instruction >> first_bit & 0x1F) as usize
}

impl Value for Fpu {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { registers, status } = self;
        section.value(registers)?;
        section.value(status)
    }
}
