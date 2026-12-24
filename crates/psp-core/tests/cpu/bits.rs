use psp_core::cpu::{Instruction, StopCause};

use crate::{
    encode::{special, special3},
    machine::{Machine, result},
};

const VALUE: u32 = 0x8765_4321;
/// A console gave the results for this value.
const BYTES: u32 = 0x8312_A4F6;

/// The shift field has the distance.
fn fixed(function: u32, extra: u32) -> u32 {
    result(special(function, 1, extra, 3, 4), 0, VALUE)
}

/// `$2` has the distance. Only its low 5 bits have a function.
fn variable(function: u32, extra: u32) -> u32 {
    result(special(function, 1, 2, 3, extra), 0xFFFF_FFE4, VALUE)
}

#[test]
fn shifts_ignore_the_free_fields() {
    for extra in 0..32 {
        assert_eq!(fixed(0, extra), 0x7654_3210, "sll {extra}");
        assert_eq!(fixed(3, extra), 0xF876_5432, "sra {extra}");
        assert_eq!(variable(4, extra), 0x7654_3210, "sllv {extra}");
        assert_eq!(variable(7, extra), 0xF876_5432, "srav {extra}");
    }
}

#[test]
fn the_low_bit_of_the_free_field_selects_a_rotation() {
    for extra in 0..32 {
        let expected = [0x0876_5432, 0x1876_5432][extra as usize & 1];
        assert_eq!(fixed(2, extra), expected, "srl and rotr {extra}");
        assert_eq!(variable(6, extra), expected, "srlv and rotrv {extra}");
    }
}

#[test]
fn count_the_first_bits() {
    let count = |function, value| result(special(function, 1, 2, 0, 0), value, 0);
    assert_eq!(count(0x16, 0x0001_0000), 15, "clz");
    assert_eq!(count(0x16, 0), 32, "clz");
    assert_eq!(count(0x17, 0xFFF0_0000), 12, "clo");
    assert_eq!(count(0x17, 0xFFFF_FFFF), 32, "clo");
}

#[test]
fn byte_and_bit_operations_ignore_rs() {
    let (wsbh, wsbw, seb) = (0x1283_F6A4, 0xF6A4_1283, 0xFFFF_FFF6);
    let (bitrev, seh) = (0x6F25_48C1, 0xFFFF_A4F6);
    for operation in 0..32 {
        let expected = match operation {
            0..16 => [wsbh, wsbw][operation as usize & 1],
            16..20 => seb,
            24..28 => seh,
            _ => bitrev,
        };
        for rs in [0, 31] {
            let instruction = special3(0x20, 3, rs, 1, operation);
            assert_eq!(result(instruction, 0, BYTES), expected, "{operation:#x}");
        }
    }
}

#[test]
fn function_18_does_nothing() {
    assert_eq!(result(special3(0x18, 3, 0, 1, 2), 0, BYTES), 0xDEAD_BEEF);
}

#[test]
fn extract_bits() {
    let extract = |first: u32, size: u32| result(special3(0, 1, 2, size - 1, first), VALUE, 0);
    assert_eq!(extract(4, 8), 0x32);
    assert_eq!(extract(0, 32), VALUE);
    assert_eq!(extract(31, 1), 1);
}

#[test]
fn insert_bits() {
    let insert = |first, last| result(special3(4, 1, 2, last, first), 0x1234_5678, 0);
    assert_eq!(insert(8, 15), 0xDEAD_78EF);
    assert_eq!(insert(0, 31), 0x1234_5678);
    assert_eq!(insert(31, 31), 0x5EAD_BEEF);
}

#[test]
fn a_bit_field_after_bit_31_stops_the_machine() {
    let cases = [special3(0, 1, 2, 8, 24), special3(4, 1, 2, 3, 4)];
    for instruction in cases {
        let unknown = StopCause::Unknown(Instruction(instruction));
        assert_eq!(Machine::new(&[instruction]).stop(), unknown);
    }
}
