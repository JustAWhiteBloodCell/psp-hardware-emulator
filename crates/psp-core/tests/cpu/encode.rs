//! Makes instructions. We compared these layouts with the output of `psp-as`.
#![allow(dead_code, reason = "each test uses a part of this module")]

pub const NOP: u32 = 0;

/// An instruction with three registers and a shift value.
pub fn special(function: u32, rd: u32, rs: u32, rt: u32, shift: u32) -> u32 {
    rs << 21 | rt << 16 | rd << 11 | shift << 6 | function
}

/// An instruction with two registers and 16 bits of data.
pub fn immediate(opcode: u32, rt: u32, rs: u32, value: u16) -> u32 {
    opcode << 26 | rs << 21 | rt << 16 | u32::from(value)
}

/// `ori rt, rs, value`
pub fn ori(rt: u32, rs: u32, value: u16) -> u32 {
    immediate(0x0D, rt, rs, value)
}

/// `j` is opcode 2 and `jal` is opcode 3.
pub fn jump(opcode: u32, target: u32) -> u32 {
    opcode << 26 | target >> 2 & 0x03FF_FFFF
}

/// A branch that compares one register with 0. The code selects the condition.
pub fn compare_zero(code: u32, rs: u32, offset: i16) -> u32 {
    immediate(1, code, rs, offset as u16)
}

/// `ext`, `ins` and the byte and bit operations.
pub fn special3(function: u32, rt: u32, rs: u32, rd: u32, shift: u32) -> u32 {
    0x1F << 26 | special(function, rd, rs, rt, shift)
}

pub const SYSCALL: u32 = 0x0C;
pub const ERET: u32 = 0x4200_0018;
pub const HALT: u32 = 0x7000_0000;

/// Copies from a COP0 register to `rt`.
pub fn mfc0(rt: u32, register: u32) -> u32 {
    0x4000_0000 | rt << 16 | register << 11
}

/// Copies from `rt` to a COP0 register.
pub fn mtc0(rt: u32, register: u32) -> u32 {
    0x4080_0000 | rt << 16 | register << 11
}

/// Reads the interrupt switch.
pub fn mfic(rt: u32) -> u32 {
    0x7000_0024 | rt << 16
}

/// Writes the interrupt switch.
pub fn mtic(rt: u32) -> u32 {
    0x7000_0026 | rt << 16
}
