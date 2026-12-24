//! Runs single FPU instructions. The encodings are from the MIPS IV instruction set.
#![allow(dead_code, reason = "each test file uses a part of this module")]

use psp_core::fpu::{Action, Fpu, Stop};

pub const NEAREST: u32 = 0;
pub const ZERO: u32 = 1;
pub const UP: u32 = 2;
pub const DOWN: u32 = 3;
pub const FLUSH: u32 = 1 << 24;

pub const ADD: u32 = 0x00;
pub const SUB: u32 = 0x01;
pub const MUL: u32 = 0x02;
pub const DIV: u32 = 0x03;
pub const SQRT: u32 = 0x04;
pub const ABS: u32 = 0x05;
pub const MOV: u32 = 0x06;
pub const NEG: u32 = 0x07;
pub const ROUND_W: u32 = 0x0C;
pub const TRUNC_W: u32 = 0x0D;
pub const CEIL_W: u32 = 0x0E;
pub const FLOOR_W: u32 = 0x0F;
pub const CVT_W: u32 = 0x24;
pub const COMPARE: u32 = 0x30;

const COP1: u32 = 0x11 << 26;
const SINGLE: u32 = 0x10 << 21;
const WORD: u32 = 0x14 << 21;

/// `op.s $f2, $f0, $f1`
pub fn single(function: u32) -> u32 {
    COP1 | SINGLE | 1 << 16 | 2 << 6 | function
}

/// `cvt.s.w $f2, $f0`
pub fn convert_word() -> u32 {
    COP1 | WORD | 2 << 6 | 0x20
}

/// `mfc1`, `cfc1`, `mtc1` and `ctc1` are the moves 0, 2, 4 and 6. The CPU register is $2.
pub fn transfer(move_type: u32, register: u32) -> u32 {
    COP1 | move_type << 21 | 2 << 16 | register << 11
}

/// `bc1f`, `bc1t`, `bc1fl` and `bc1tl` are the types 0 to 3.
pub fn branch(branch_type: u32) -> u32 {
    COP1 | 8 << 21 | branch_type << 16 | 0x10
}

pub fn read_control(fpu: &mut Fpu, register: u32) -> u32 {
    match fpu.execute(transfer(2, register), 0) {
        Ok(Action::WriteCpuRegister(value)) => value,
        other => panic!("cfc1 gave {other:?}"),
    }
}

pub fn write_control(fpu: &mut Fpu, value: u32) -> Result<Action, Stop> {
    fpu.execute(transfer(6, 31), value)
}

pub fn with_control(control: u32) -> Fpu {
    let mut fpu = Fpu::new();
    write_control(&mut fpu, control).unwrap();
    fpu
}

/// Runs the instruction with `$f0 = a` and `$f1 = b`. Returns the bits of `$f2`.
pub fn run(control: u32, instruction: u32, a: u32, b: u32) -> u32 {
    let mut fpu = with_control(control);
    fpu.set_register(0, a);
    fpu.set_register(1, b);
    assert_eq!(fpu.execute(instruction, 0), Ok(Action::Continue));
    fpu.register(2)
}

/// Each row has two operands and the results of `add`, `sub`, `mul` and `div`.
pub fn check_arithmetic(control: u32, rows: &[[u32; 6]]) {
    for row in rows {
        for (function, expected) in [ADD, SUB, MUL, DIV].into_iter().zip(&row[2..]) {
            let result = run(control, single(function), row[0], row[1]);
            assert_eq!(
                result, *expected,
                "function {function}, control {control:#x}, {:08x} {:08x} gave {result:08x}, not {expected:08x}",
                row[0], row[1]
            );
        }
    }
}
