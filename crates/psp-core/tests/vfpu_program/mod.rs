//! Runs single VFPU instructions. We compared the encodings with the output of `psp-as`.
#![allow(dead_code, reason = "each test file uses a part of this module")]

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
