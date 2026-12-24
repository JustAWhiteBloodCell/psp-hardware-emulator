//! A branch in the delay slot of a different branch. All results are from a console.
//! See docs/hardware/cpu.md#a-branch-in-a-delay-slot

use crate::{
    encode::{NOP, compare_zero, immediate, jump, ori, special},
    machine::{CODE, Machine},
};

const FALL_1: u32 = 1;
const FALL_2: u32 = 2;
const OUTER_TARGET: u32 = 4;
const INNER_TARGET: u32 = 8;

const OUTER: u32 = CODE + 0x20;
const INNER: u32 = CODE + 0x30;

const BNE: u32 = 0x05;
const BNEL: u32 = 0x15;

/// Gives the instructions that ran, and the link register.
fn run(outer: u32, inner: u32) -> (u32, u32) {
    let mut program = [NOP; 16];
    program[..4].copy_from_slice(&[outer, inner, ori(1, 1, 1), ori(1, 1, 2)]);
    program[8] = ori(1, 1, 4);
    program[12] = ori(1, 1, 8);
    // Each path stops in a loop before it gets to the next group.
    for (index, slot) in [4, 9, 13].into_iter().enumerate() {
        program[slot] = compare_zero(1, 0, -1);
        assert_eq!(program[slot + 1], NOP, "group {index}");
    }
    let machine = Machine::new(&program).with(&[(2, INNER)]).run(12);
    (machine.cpu.register(1), machine.cpu.register(31))
}

fn branch(opcode: u32, from: u32, to: u32) -> u32 {
    immediate(opcode, 0, 0, ((to - from - 4) / 4) as u16)
}

/// Always goes to its target. It is `bgez $0`.
fn taken(from: u32, to: u32) -> u32 {
    compare_zero(1, 0, ((to - from - 4) / 4) as i16)
}

fn taken_with_link(from: u32, to: u32) -> u32 {
    compare_zero(0x11, 0, ((to - from - 4) / 4) as i16)
}

#[test]
fn a_jump_with_a_jump_or_taken_branch_in_its_slot_goes_to_the_inner_target() {
    let slot = CODE + 4;
    for inner in [jump(2, INNER), taken(slot, INNER), special(8, 0, 2, 0, 0)] {
        assert_eq!(run(jump(2, OUTER), inner), (INNER_TARGET, 0));
    }
}

#[test]
fn a_link_in_the_slot_of_a_jump_points_to_the_outer_target() {
    let slot = CODE + 4;
    let expected = (INNER_TARGET, OUTER);
    assert_eq!(run(jump(2, OUTER), jump(3, INNER)), expected);
    assert_eq!(run(jump(3, OUTER), taken_with_link(slot, INNER)), expected);
}

#[test]
fn a_taken_branch_ignores_a_jump_in_its_slot_but_not_the_link() {
    let outer = taken(CODE, OUTER);
    assert_eq!(run(outer, jump(2, INNER)), (OUTER_TARGET, 0));
    assert_eq!(run(outer, jump(3, INNER)), (OUTER_TARGET, CODE + 12));
}

#[test]
fn a_taken_branch_in_the_slot_of_a_taken_branch_goes_to_the_inner_target() {
    let (outer, slot) = (taken(CODE, OUTER), CODE + 4);
    assert_eq!(run(outer, taken(slot, INNER)), (INNER_TARGET, 0));
    let expected = (INNER_TARGET, CODE + 12);
    assert_eq!(run(outer, taken_with_link(slot, INNER)), expected);
}

#[test]
fn an_inner_branch_that_is_not_taken_has_no_effect_on_a_taken_one() {
    for opcode in [BNE, BNEL] {
        let inner = branch(opcode, CODE + 4, INNER);
        assert_eq!(run(jump(2, OUTER), inner), (OUTER_TARGET, 0));
        assert_eq!(run(taken(CODE, OUTER), inner), (OUTER_TARGET, 0));
    }
}

#[test]
fn an_inner_branch_operates_normally_after_a_branch_that_is_not_taken() {
    let (outer, slot) = (branch(BNE, CODE, OUTER), CODE + 4);
    let to_inner = FALL_1 | INNER_TARGET;
    assert_eq!(run(outer, jump(3, INNER)), (to_inner, CODE + 12));
    assert_eq!(run(outer, taken(slot, INNER)), (to_inner, 0));
    assert_eq!(run(outer, branch(BNEL, slot, INNER)), (FALL_2, 0));
}

#[test]
fn a_skipped_jump_still_jumps_but_does_not_link() {
    let outer = branch(BNEL, CODE, OUTER);
    let to_inner = FALL_1 | INNER_TARGET;
    for inner in [jump(2, INNER), jump(3, INNER), special(9, 31, 2, 0, 0)] {
        assert_eq!(run(outer, inner), (to_inner, 0));
    }
    let skipped = taken_with_link(CODE + 4, INNER);
    assert_eq!(run(outer, skipped), (FALL_1 | FALL_2, 0));
}
