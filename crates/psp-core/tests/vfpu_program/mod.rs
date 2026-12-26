//! Runs single VFPU instructions. We compared the encodings with the output of `psp-as`.
#![allow(dead_code, reason = "each test file uses a part of this module")]

pub mod recorded;

use psp_core::vfpu::{Action, Unknown, Vfpu};

pub const SINGLE: u32 = 0;
pub const PAIR: u32 = 1 << 7;
pub const TRIPLE: u32 = 1 << 15;
pub const QUAD: u32 = 1 << 15 | 1 << 7;

/// The control registers, without the bit that `mfvc` and `mtvc` set.
pub const PREFIX_S: u32 = 0;
pub const PREFIX_T: u32 = 1;
pub const PREFIX_D: u32 = 2;
pub const CONDITION: u32 = 3;
pub const REVISION: u32 = 7;
pub const RANDOM: u32 = 8;

const MFV: u32 = 0x4860_0000;
const MTV: u32 = 0x48E0_0000;
const CONTROL: u32 = 1 << 7;
const VMOV: u32 = 0xD000_0000;
const VMMOV: u32 = 0xF380_0000;

/// The number of `S<matrix><column><row>`.
pub fn single(matrix: u32, column: u32, row: u32) -> u32 {
    row << 5 | matrix << 2 | column
}

pub fn mfv(register: u32) -> u32 {
    MFV | register
}

pub fn mtv(register: u32) -> u32 {
    MTV | register
}

pub fn mfvc(control: u32) -> u32 {
    MFV | CONTROL | control
}

pub fn mtvc(control: u32) -> u32 {
    MTV | CONTROL | control
}

pub fn vpfxs(prefix: u32) -> u32 {
    0xDC00_0000 | prefix
}

pub fn vpfxt(prefix: u32) -> u32 {
    0xDD00_0000 | prefix
}

pub fn vpfxd(prefix: u32) -> u32 {
    0xDE00_0000 | prefix
}

pub fn vmov(size: u32, to: u32, from: u32) -> u32 {
    VMOV | size | from << 8 | to
}

pub fn vmmov(size: u32, to: u32, from: u32) -> u32 {
    VMMOV | size | from << 8 | to
}

/// `S<matrix><column><row>` contains `1000 + matrix * 100 + column * 10 + row`.
pub fn numbered() -> Vfpu {
    let mut vfpu = Vfpu::new();
    for number in 0..128 {
        let (matrix, column, row) = (number >> 2 & 7, number & 3, number >> 5);
        set(&mut vfpu, number, 1000 + matrix * 100 + column * 10 + row);
    }
    vfpu
}

/// The same numbers as in `numbered`, but as single-precision numbers.
pub fn numbered_floats() -> Vfpu {
    let mut vfpu = numbered();
    for number in 0..128 {
        let value = get(&mut vfpu, number);
        set(&mut vfpu, number, f32::from(value as u16).to_bits());
    }
    vfpu
}

pub fn run(vfpu: &mut Vfpu, instructions: &[u32]) {
    for instruction in instructions {
        let result = vfpu.execute(*instruction, 0);
        assert_eq!(result, Ok(Action::Continue), "{instruction:#010x}");
    }
}

pub fn stops(vfpu: &mut Vfpu, instruction: u32) -> bool {
    vfpu.execute(instruction, 0) == Err(Unknown)
}

fn read(vfpu: &mut Vfpu, instruction: u32) -> u32 {
    match vfpu.execute(instruction, 0) {
        Ok(Action::WriteCpuRegister(value)) => value,
        other => panic!("{instruction:#010x} gave {other:?}"),
    }
}

pub fn get(vfpu: &mut Vfpu, register: u32) -> u32 {
    read(vfpu, mfv(register))
}

pub fn set(vfpu: &mut Vfpu, register: u32, value: u32) {
    assert_eq!(vfpu.execute(mtv(register), value), Ok(Action::Continue));
}

pub fn get_control(vfpu: &mut Vfpu, control: u32) -> u32 {
    read(vfpu, mfvc(control))
}

pub fn set_control(vfpu: &mut Vfpu, control: u32, value: u32) {
    assert_eq!(vfpu.execute(mtvc(control), value), Ok(Action::Continue));
}

/// Column 0 of a matrix.
pub fn column(vfpu: &mut Vfpu, matrix: u32) -> [u32; 4] {
    std::array::from_fn(|row| get(vfpu, single(matrix, 0, row as u32)))
}

pub fn set_column(vfpu: &mut Vfpu, matrix: u32, values: [u32; 4]) {
    for (row, value) in (0..).zip(values) {
        set(vfpu, single(matrix, 0, row), value);
    }
}

pub const NAN: u32 = 0x7F80_0001;
pub const INFINITY: u32 = 0x7F80_0000;
pub const SIGN: u32 = 1 << 31;
pub const ONE: u32 = 0x3F80_0000;
/// Shows which lanes an instruction does not write.
pub const OLD: u32 = 0xDEAD_BEEF;

/// `opcode.size C000, C100, C200`, after these prefix instructions.
pub fn two_with(prefixes: &[u32], opcode: u32, s: [u32; 4], t: [u32; 4]) -> [u32; 4] {
    let mut vfpu = Vfpu::new();
    set_column(&mut vfpu, 0, [OLD; 4]);
    set_column(&mut vfpu, 1, s);
    set_column(&mut vfpu, 2, t);
    run(&mut vfpu, prefixes);
    run(&mut vfpu, &[opcode | 8 << 16 | 4 << 8]);
    column(&mut vfpu, 0)
}

pub fn two(opcode: u32, s: [u32; 4], t: [u32; 4]) -> [u32; 4] {
    two_with(&[], opcode, s, t)
}

/// `opcode.size C000, C100`, after these prefix instructions.
pub fn one_with(prefixes: &[u32], opcode: u32, s: [u32; 4]) -> [u32; 4] {
    let mut vfpu = Vfpu::new();
    set_column(&mut vfpu, 0, [OLD; 4]);
    set_column(&mut vfpu, 1, s);
    run(&mut vfpu, prefixes);
    run(&mut vfpu, &[opcode | 4 << 8]);
    column(&mut vfpu, 0)
}

pub fn one(opcode: u32, s: [u32; 4]) -> [u32; 4] {
    one_with(&[], opcode, s)
}

/// The bits of small numbers, which are exact.
pub fn numbers<const N: usize>(values: [f32; N]) -> [u32; N] {
    values.map(f32::to_bits)
}

/// The prefixes of the console test `prefix_consume`: `[-y,-x,-w,-z]`, `[1,1/2,3,0]` and the
/// limit from 0 to 1 in each lane.
pub const CONSUMED: [u32; 3] = [0xDC0F_00B1, 0xDD00_F40D, 0xDE00_0055];
