use crate::{
    encode::{NOP, compare_zero, immediate, jump, ori, special},
    machine::{CODE, Machine},
};

const MINUS_1: u32 = 0xFFFF_FFFF;
const LINK: usize = 31;

/// The branch goes to the last instruction. Each instruction sets one bit.
fn path(branch: u32, rs: u32, rt: u32) -> (u32, u32) {
    let program = [branch, ori(1, 1, 1), ori(1, 1, 2), ori(1, 1, 4), NOP, NOP];
    let registers = [(2, rs), (3, rt)];
    let machine = Machine::new(&program).with(&registers).run(4);
    (machine.cpu.register(1), machine.cpu.register(LINK))
}

const TAKEN: u32 = 0b101;
const NOT_TAKEN: u32 = 0b111;
const SKIPPED_SLOT: u32 = 0b110;

#[test]
fn compare_two_registers() {
    for (opcode, taken_if_equal) in [(0x04, true), (0x05, false)] {
        for (rt, equal) in [(5, true), (6, false)] {
            let taken = equal == taken_if_equal;
            let branch = |opcode| immediate(opcode, 3, 2, 2);
            let expected = if taken { TAKEN } else { NOT_TAKEN };
            assert_eq!(path(branch(opcode), 5, rt).0, expected);
            let likely = if taken { TAKEN } else { SKIPPED_SLOT };
            assert_eq!(path(branch(opcode + 0x10), 5, rt).0, likely);
        }
    }
}

#[test]
fn compare_with_0() {
    // For each branch: the results for -1, 0 and 1.
    let cases = [
        (immediate(0x06, 0, 2, 2), [true, true, false]),
        (immediate(0x07, 0, 2, 2), [false, false, true]),
        (compare_zero(0, 2, 2), [true, false, false]),
        (compare_zero(1, 2, 2), [false, true, true]),
    ];
    for (branch, taken) in cases {
        for (value, taken) in [MINUS_1, 0, 1].into_iter().zip(taken) {
            let expected = if taken { TAKEN } else { NOT_TAKEN };
            assert_eq!(path(branch, value, 0), (expected, 0), "{branch:#x}");
        }
    }
}

#[test]
fn likely_branches_with_0_skip_the_slot() {
    assert_eq!(path(immediate(0x16, 0, 2, 2), 1, 0).0, SKIPPED_SLOT);
    assert_eq!(path(immediate(0x17, 0, 2, 2), 1, 0).0, TAKEN);
    assert_eq!(path(compare_zero(2, 2, 2), 1, 0).0, SKIPPED_SLOT);
    assert_eq!(path(compare_zero(3, 2, 2), 1, 0).0, TAKEN);
}

#[test]
fn a_branch_with_link_always_links() {
    let link = CODE + 8;
    assert_eq!(path(compare_zero(0x10, 2, 2), 1, 0), (NOT_TAKEN, link));
    assert_eq!(path(compare_zero(0x11, 2, 2), 1, 0), (TAKEN, link));
    assert_eq!(path(compare_zero(0x12, 2, 2), 1, 0), (SKIPPED_SLOT, link));
    assert_eq!(path(compare_zero(0x13, 2, 2), 1, 0), (TAKEN, link));
}

#[test]
fn a_branch_can_go_back() {
    let machine = Machine::new(&[NOP, compare_zero(1, 0, -2), NOP]).run(3);
    assert_eq!(machine.cpu.pc().0, CODE);
}

#[test]
fn jumps() {
    let target = CODE + 12;
    assert_eq!(path(jump(2, target), 0, 0), (TAKEN, 0), "j");
    assert_eq!(path(jump(3, target), 0, 0), (TAKEN, CODE + 8), "jal");
    assert_eq!(path(special(8, 0, 2, 0, 0), target, 0), (TAKEN, 0), "jr");
    let jalr = special(9, 31, 2, 0, 0);
    assert_eq!(path(jalr, target, 0), (TAKEN, CODE + 8), "jalr");
}

#[test]
fn a_register_jump_ignores_the_two_low_bits() {
    for low in 0..4 {
        let program = [special(8, 0, 2, 0, 0), NOP];
        let machine = Machine::new(&program).with(&[(2, CODE + 0x40 + low)]);
        assert_eq!(machine.run(2).cpu.pc().0, CODE + 0x40);
    }
}

#[test]
fn jalr_reads_the_target_before_it_links() {
    let program = [special(9, 2, 2, 0, 0), NOP];
    let machine = Machine::new(&program).with(&[(2, CODE + 0x40)]).run(2);
    assert_eq!(machine.cpu.pc().0, CODE + 0x40);
    assert_eq!(machine.cpu.register(2), CODE + 8);
}
