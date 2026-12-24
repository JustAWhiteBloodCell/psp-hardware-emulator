use psp_core::cpu::{Exception, StopCause};

use crate::{
    encode::{immediate, special},
    machine::{Machine, result},
};

const MIN: u32 = 0x8000_0000;
const MAX: u32 = 0x7FFF_FFFF;

fn three(function: u32, rs: u32, rt: u32) -> u32 {
    result(special(function, 1, 2, 3, 0), rs, rt)
}

fn with_value(opcode: u32, rs: u32, value: u16) -> u32 {
    result(immediate(opcode, 1, 2, value), rs, 0)
}

#[test]
fn add_and_subtract() {
    assert_eq!(three(0x20, 5, 0xFFFF_FFFE), 3, "add");
    assert_eq!(three(0x21, MAX, 1), MIN, "addu");
    assert_eq!(three(0x22, 5, 7), 0xFFFF_FFFE, "sub");
    assert_eq!(three(0x23, 0, 1), 0xFFFF_FFFF, "subu");
}

#[test]
fn logic() {
    let (a, b) = (0xFF00_F0F0, 0x0FF0_FF00);
    assert_eq!(three(0x24, a, b), 0x0F00_F000, "and");
    assert_eq!(three(0x25, a, b), 0xFFF0_FFF0, "or");
    assert_eq!(three(0x26, a, b), 0xF0F0_0FF0, "xor");
    assert_eq!(three(0x27, a, b), 0x000F_000F, "nor");
}

#[test]
fn compare() {
    assert_eq!(three(0x2A, MIN, 1), 1, "slt");
    assert_eq!(three(0x2B, MIN, 1), 0, "sltu");
    assert_eq!(three(0x2C, 0xFFFF_FFFF, 1), 1, "max");
    assert_eq!(three(0x2D, 0xFFFF_FFFF, 1), 0xFFFF_FFFF, "min");
}

#[test]
fn conditional_moves() {
    assert_eq!(three(0x0A, 7, 0), 7, "movz");
    assert_eq!(three(0x0A, 7, 1), 0xDEAD_BEEF, "movz");
    assert_eq!(three(0x0B, 7, 1), 7, "movn");
    assert_eq!(three(0x0B, 7, 0), 0xDEAD_BEEF, "movn");
}

#[test]
fn immediate_values() {
    assert_eq!(with_value(0x08, 1, 0xFFFF), 0, "addi");
    assert_eq!(with_value(0x09, MAX, 1), MIN, "addiu");
    assert_eq!(with_value(0x0A, 0xFFFF_FFFE, 0xFFFF), 1, "slti");
    // The value gets a sign before the unsigned comparison.
    assert_eq!(with_value(0x0B, 5, 0xFFFF), 1, "sltiu");
    assert_eq!(with_value(0x0C, 0xFFFF_FFFF, 0xF00F), 0xF00F, "andi");
    assert_eq!(with_value(0x0D, 0x1000_0000, 0x8001), 0x1000_8001, "ori");
    assert_eq!(with_value(0x0E, 0xFFFF_FFFF, 0x8001), 0xFFFF_7FFE, "xori");
    assert_eq!(with_value(0x0F, 0, 0x8001), 0x8001_0000, "lui");
}

#[test]
fn an_overflow_is_an_exception() {
    let cases = [
        (special(0x20, 1, 2, 3, 0), MAX, 1),
        (special(0x22, 1, 2, 3, 0), MIN, 1),
        (immediate(0x08, 1, 2, 1), MAX, 0),
    ];
    for (instruction, second, third) in cases {
        let registers = [(1, 9), (2, second), (3, third)];
        let mut machine = Machine::new(&[instruction]).with(&registers);
        assert_eq!(machine.stop(), StopCause::Exception(Exception::Overflow));
        assert_eq!(machine.cpu.register(1), 9, "{instruction:#x}");
    }
}

#[test]
fn register_0_is_always_0() {
    let machine = Machine::new(&[immediate(0x09, 0, 0, 5)]).run(1);
    assert_eq!(machine.cpu.register(0), 0);
}
