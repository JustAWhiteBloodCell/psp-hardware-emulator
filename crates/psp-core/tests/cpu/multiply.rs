use crate::{encode::special, machine::Machine};

const MFHI: u32 = 0x10;
const MTHI: u32 = 0x11;
const MFLO: u32 = 0x12;
const MTLO: u32 = 0x13;

/// Runs one instruction with HI = 1 and LO = 2 before it, and gives HI and LO.
fn hi_lo(function: u32, rs: u32, rt: u32) -> (u32, u32) {
    let program = [
        special(MTHI, 0, 4, 0, 0),
        special(MTLO, 0, 5, 0, 0),
        special(function, 0, 2, 3, 0),
        special(MFHI, 6, 0, 0, 0),
        special(MFLO, 7, 0, 0, 0),
    ];
    let registers = [(2, rs), (3, rt), (4, 1), (5, 2)];
    let machine = Machine::new(&program).with(&registers).run(5);
    (machine.cpu.register(6), machine.cpu.register(7))
}

#[test]
fn multiply() {
    let minus_2 = 0xFFFF_FFFE;
    assert_eq!(hi_lo(0x18, minus_2, 3), (0xFFFF_FFFF, 0xFFFF_FFFA), "mult");
    assert_eq!(hi_lo(0x19, minus_2, 3), (2, 0xFFFF_FFFA), "multu");
}

#[test]
fn multiply_and_add() {
    // The accumulator starts at 0x1_0000_0002.
    let minus_1 = 0xFFFF_FFFF;
    assert_eq!(hi_lo(0x1C, minus_1, 3), (0, 0xFFFF_FFFF), "madd");
    assert_eq!(hi_lo(0x1D, minus_1, 3), (3, 0xFFFF_FFFF), "maddu");
    assert_eq!(hi_lo(0x2E, minus_1, 3), (1, 5), "msub");
    assert_eq!(hi_lo(0x2F, minus_1, 3), (0xFFFF_FFFE, 5), "msubu");
}

#[test]
fn divide() {
    let minus_7 = 0xFFFF_FFF9;
    assert_eq!(hi_lo(0x1A, 100, minus_7), (2, 0xFFFF_FFF2), "div");
    assert_eq!(
        hi_lo(0x1A, 0xFFFF_FF9C, 7),
        (0xFFFF_FFFE, 0xFFFF_FFF2),
        "div"
    );
    assert_eq!(hi_lo(0x1B, 0xFFFF_FF9C, 7), (2, 0x2492_4916), "divu");
}

#[test]
fn the_largest_signed_division_has_no_exception() {
    assert_eq!(hi_lo(0x1A, 0x8000_0000, 0xFFFF_FFFF), (0, 0x8000_0000));
}

#[test]
fn signed_division_by_0() {
    for (value, quotient) in [(0, 0xFFFF_FFFF), (100, 0xFFFF_FFFF), (0xFFFF_FF9C, 1)] {
        assert_eq!(hi_lo(0x1A, value, 0), (value, quotient));
    }
}

#[test]
fn unsigned_division_by_0() {
    let small = [0, 1, 0x64];
    let large = [0x1234_5678, 0xFFFF_FF9C];
    for value in small {
        assert_eq!(hi_lo(0x1B, value, 0), (value, 0xFFFF));
    }
    for value in large {
        assert_eq!(hi_lo(0x1B, value, 0), (value, 0xFFFF_FFFF));
    }
}
