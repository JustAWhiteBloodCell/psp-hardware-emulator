//! Each usual instruction gives the same result in the fast part.

use crate::{
    encode::{ERET, NOP, compare_zero, immediate, jump, mfc0, mtc0, special},
    pair::{CODE, DATA, Pair},
};

const VALUES: [u32; 6] = [0, 1, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFF, 0x1234_5687];
const COUNT: u32 = 9;
const COMPARE: u32 = 11;
const STATUS: u32 = 12;
const EBASE: u32 = 25;

/// Runs one instruction with all pairs of values in registers 3 and 4.
fn compare(pair: &mut Pair, instruction: u32) {
    // `mfhi` and `mflo` show the results of the multiplier.
    let show = [special(0x10, 8, 0, 0, 0), special(0x12, 9, 0, 0, 0)];
    pair.put(CODE, &[instruction, NOP, show[0], show[1]]);
    for first in VALUES {
        for second in VALUES {
            pair.set(&[(2, 0x5555_5555), (3, first), (4, second)]);
            pair.run_from(CODE, 4);
        }
    }
}

#[test]
fn each_operation_with_registers() {
    let mut pair = Pair::new(&[]);
    // `syscall`, `break` and the numbers without an instruction are not here.
    let functions = [0x00, 0x02, 0x03, 0x04, 0x06, 0x07, 0x0A, 0x0B, 0x0F];
    let functions = functions.into_iter().chain(0x10..=0x13).chain(0x16..=0x1D);
    let functions = functions
        .chain([0x21])
        .chain(0x23..=0x27)
        .chain(0x2A..=0x2F);
    for function in functions {
        for shift in [0, 5, 31] {
            compare(&mut pair, special(function, 2, 3, 4, shift));
        }
    }
    // The two rotations.
    compare(&mut pair, special(0x02, 2, 1, 4, 7));
    compare(&mut pair, special(0x06, 2, 3, 4, 1));
}

#[test]
fn each_operation_with_an_operand() {
    let mut pair = Pair::new(&[]);
    for opcode in 0x09..=0x0F {
        for operand in [0, 1, 0x7FFF, 0x8000, 0xFFFF] {
            compare(&mut pair, immediate(opcode, 2, 3, operand));
        }
    }
}

/// Register 0 keeps its value.
#[test]
fn a_result_for_register_0_has_no_effect() {
    let mut pair = Pair::new(&[]);
    compare(&mut pair, immediate(0x09, 0, 3, 5));
    compare(&mut pair, special(0x21, 0, 3, 4, 0));
}

#[test]
fn each_load_and_store() {
    for offset in 0..4 {
        for opcode in [0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26] {
            let size = [1, 2, 1, 4, 1, 2, 1][opcode as usize - 0x20];
            if offset % size == 0 {
                let mut pair = Pair::new(&[immediate(opcode, 2, 3, offset as u16)]);
                pair.put(DATA, &[0x8091_A2F3]);
                pair.set(&[(2, 0x1122_3344), (3, DATA)]);
                pair.run(3);
            }
        }
        for (opcode, size) in [(0x28, 1), (0x29, 2), (0x2A, 1), (0x2B, 4), (0x2E, 1)] {
            if offset % size == 0 {
                let mut pair = Pair::new(&[immediate(opcode, 2, 3, offset as u16)]);
                pair.set(&[(2, 0x8091_A2F3), (3, DATA)]);
                pair.run(3);
            }
        }
    }
}

/// Each path adds a different bit to register 2.
#[test]
fn each_branch_and_jump() {
    let mark = |bit: u32| immediate(0x0D, 2, 2, 1 << bit);
    let mut pair = Pair::new(&[]);
    let target = CODE + 0x18;
    pair.put(
        CODE,
        &[NOP, mark(0), mark(1), mark(2), NOP, NOP, mark(3), mark(4)],
    );
    let branches = [0x04, 0x05, 0x06, 0x07, 0x14, 0x15, 0x16, 0x17];
    let branches = branches.map(|opcode| immediate(opcode, 4, 3, 5));
    let on_sign = [0, 1, 2, 3, 0x10, 0x11, 0x12, 0x13].map(|code| compare_zero(code, 3, 5));
    let jumps = [jump(2, target), jump(3, target)];
    for instruction in branches.into_iter().chain(on_sign).chain(jumps) {
        pair.put(CODE, &[instruction]);
        for first in VALUES {
            pair.set(&[(2, 0), (3, first), (4, 1), (31, 0)]);
            pair.run_from(CODE, 5);
        }
    }
    for instruction in [special(0x08, 0, 3, 0, 0), special(0x09, 31, 3, 0, 0)] {
        pair.put(CODE, &[instruction]);
        pair.set(&[(2, 0), (3, target)]);
        assert_eq!(pair.run_from(CODE, 4), 0b11001);
    }
}

/// The timer gives an interrupt in the middle of usual instructions, and `mfc0` reads the time.
#[test]
fn the_timer_is_not_late() {
    let add = |register| immediate(0x09, register, register, 1);
    let loop_code = [add(2), add(5), jump(2, CODE), add(6)];
    let mut pair = Pair::new(&loop_code);
    let handler = DATA + 0x1000;
    let next = immediate(0x09, 7, 7, 101);
    pair.put(
        handler,
        &[mfc0(8, COUNT), next, mtc0(7, COMPARE), add(9), ERET],
    );
    let start = CODE + 0x100;
    let code = [
        mtc0(3, EBASE),
        mfc0(7, COUNT),
        next,
        mtc0(7, COMPARE),
        mtc0(4, STATUS),
        jump(2, CODE),
        NOP,
    ];
    pair.put(start, &code);
    pair.set(&[(3, handler), (4, 1 << 15 | 1)]);
    pair.run_from(start, 50);
    for steps in [1, 99, 1000, 7] {
        pair.run(steps);
    }
    assert_eq!(pair.machines[0].cpu.register(9), 11, "interrupts");
}
