//! The connection between the CPU and the VFPU. The VFPU has its own tests.
//! See docs/hardware/vfpu.md#loads-and-stores for the source of each expected value.

use psp_core::{
    address::VirtAddr,
    cpu::{Instruction, StopCause},
};

use crate::{
    encode::immediate,
    machine::{CODE, DATA, HANDLER, Machine, cop0},
};

const VFPU_ON: u32 = 1 << 30;

const COP2: u32 = 0x12;
const LV_S: u32 = 0x32;
const LVL_Q: u32 = 0x35;
const LV_Q: u32 = 0x36;
const SV_S: u32 = 0x3A;
const SVL_Q: u32 = 0x3D;
const SV_Q: u32 = 0x3E;
/// This bit makes `lvr.q` from `lvl.q`, and `svr.q` from `svl.q`.
const RIGHT: u16 = 2;

/// The VFPU registers in these tests: a column of matrix 0, and the row R000.
const COLUMN: u32 = 0;
const ROW: u16 = 1;

const WORDS: [u32; 4] = [0xDEAD_0101, 0xDEAD_0202, 0xDEAD_0303, 0xDEAD_0404];

/// `mfv $1, S<number>`
fn mfv(number: u32) -> u32 {
    immediate(COP2, 1, 3, number as u16)
}

/// `mtv $rt, S<number>`
fn mtv(rt: u32, number: u32) -> u32 {
    immediate(COP2, rt, 7, number as u16)
}

/// `mtvc $rt, $<number>`
fn mtvc(rt: u32, number: u32) -> u32 {
    mtv(rt, number)
}

/// An access to the address in `$2` plus an offset.
fn access(opcode: u32, register: u32, offset: u16) -> u32 {
    immediate(opcode, register, 2, offset)
}

fn machine(program: &[u32]) -> Machine {
    let mut machine = Machine::new(program)
        .with_status(VFPU_ON)
        .with(&[(2, DATA)]);
    for (address, word) in (DATA..).step_by(4).zip(WORDS) {
        machine.store(address, word);
    }
    machine
}

/// Runs a load, and gives four registers. `step` is the distance of their numbers.
fn loaded(load: u32, step: u32) -> [u32; 4] {
    std::array::from_fn(|lane| {
        let program = [load, mfv(lane as u32 * step)];
        machine(&program).run(2).cpu.register(1)
    })
}

/// Puts 1 to 4 in the column C000, runs a store, and gives the memory.
fn stored(store: u32) -> [u32; 4] {
    let program = [mtv(4, 0), mtv(5, 0x20), mtv(6, 0x40), mtv(7, 0x60), store];
    let registers = [(4, 1), (5, 2), (6, 3), (7, 4)];
    let mut machine = machine(&program).with(&registers).run(5);
    std::array::from_fn(|word| machine.load(DATA + word as u32 * 4))
}

/// The registers contain 0x7F800001 after power-on.
const OLD: u32 = 0x7F80_0001;

#[test]
fn lv_s_and_sv_s_access_one_register() {
    // lv.s S012, 4($2) and sv.s S012, 12($2)
    let program = [access(LV_S, 1, 4 | 2), access(SV_S, 1, 12 | 2), mfv(0x41)];
    let mut machine = machine(&program).run(3);
    assert_eq!(machine.cpu.register(1), WORDS[1]);
    assert_eq!(machine.load(DATA + 12), WORDS[1]);
}

#[test]
fn lv_q_loads_a_column_or_a_row() {
    assert_eq!(loaded(access(LV_Q, COLUMN, 0), 0x20), WORDS);
    assert_eq!(loaded(access(LV_Q, COLUMN, ROW), 1), WORDS);
}

#[test]
fn sv_q_stores_a_column_or_a_row() {
    assert_eq!(stored(access(SV_Q, COLUMN, 0)), [1, 2, 3, 4]);
    assert_eq!(stored(access(SV_Q, COLUMN, ROW)), [1, OLD, OLD, OLD]);
}

#[test]
fn sv_q_with_the_write_back_bit_also_stores() {
    assert_eq!(stored(access(SV_Q, COLUMN, 2)), [1, 2, 3, 4]);
}

#[test]
fn a_negative_offset_is_correct() {
    let load = access(LV_Q, COLUMN, -16_i16 as u16);
    let result = machine(&[load, mfv(0)]).with(&[(2, DATA + 16)]).run(2);
    assert_eq!(result.cpu.register(1), WORDS[0]);
}

#[test]
fn lvl_q_loads_the_last_lanes() {
    let [a, b, c, d] = WORDS;
    let at = |offset| loaded(access(LVL_Q, COLUMN, offset), 0x20);
    assert_eq!(at(0), [OLD, OLD, OLD, a]);
    assert_eq!(at(4), [OLD, OLD, a, b]);
    assert_eq!(at(8), [OLD, a, b, c]);
    assert_eq!(at(12), [a, b, c, d]);
}

#[test]
fn lvr_q_loads_the_first_lanes() {
    let [a, b, c, d] = WORDS;
    let at = |offset| loaded(access(LVL_Q, COLUMN, offset | RIGHT), 0x20);
    assert_eq!(at(0), [a, b, c, d]);
    assert_eq!(at(4), [b, c, d, OLD]);
    assert_eq!(at(8), [c, d, OLD, OLD]);
    assert_eq!(at(12), [d, OLD, OLD, OLD]);
}

#[test]
fn svl_q_stores_the_last_lanes() {
    let [_, b, c, d] = WORDS;
    let at = |offset| stored(access(SVL_Q, COLUMN, offset));
    assert_eq!(at(0), [4, b, c, d]);
    assert_eq!(at(4), [3, 4, c, d]);
    assert_eq!(at(8), [2, 3, 4, d]);
    assert_eq!(at(12), [1, 2, 3, 4]);
}

#[test]
fn svr_q_stores_the_first_lanes() {
    let [a, b, c, _] = WORDS;
    let at = |offset| stored(access(SVL_Q, COLUMN, offset | RIGHT));
    assert_eq!(at(0), [1, 2, 3, 4]);
    assert_eq!(at(4), [a, 1, 2, 3]);
    assert_eq!(at(8), [a, b, 1, 2]);
    assert_eq!(at(12), [a, b, c, 1]);
}

#[test]
fn the_left_and_right_loads_ignore_the_two_low_bits_of_the_address() {
    let result = machine(&[access(LVL_Q, COLUMN, 0), mfv(0x60)])
        .with(&[(2, DATA + 3)])
        .run(2);
    assert_eq!(result.cpu.register(1), WORDS[0]);
}

#[test]
fn an_address_that_is_not_aligned_gives_an_exception() {
    for (opcode, distance, code) in [(LV_S, 2, 4), (SV_S, 2, 5), (LV_Q, 4, 4), (SV_Q, 4, 5)] {
        let program = [access(opcode, 0, 0)];
        let mut machine = machine(&program).with(&[(2, DATA + distance)]).run(1);
        assert_eq!(machine.cop0(cop0::CAUSE), code << 2, "{opcode:#x}");
        assert_eq!(machine.cop0(cop0::BAD_ADDRESS), DATA + distance);
        assert_eq!(machine.cpu.pc(), VirtAddr(HANDLER));
    }
}

#[test]
fn a_load_does_not_use_the_prefixes() {
    // vpfxd m, m, m, m
    let program = [0xDE00_0F00, access(LV_Q, COLUMN, 0), mfv(0)];
    let machine = machine(&program).run(3);
    assert_eq!(machine.cpu.register(1), WORDS[0]);
}

#[test]
fn an_unknown_vfpu_instruction_stops_the_machine() {
    // lv.q with bit 1, and `vsync 5`
    for word in [access(LV_Q, 0, 2), 0xFFFF_0005] {
        let cause = machine(&[word]).stop();
        assert_eq!(cause, StopCause::Unknown(Instruction(word)));
    }
}

#[test]
fn each_vfpu_opcode_gives_an_exception_if_the_vfpu_is_off() {
    let opcodes = [
        0x12, 0x18, 0x19, 0x1B, 0x32, 0x34, 0x35, 0x36, 0x37, 0x3A, 0x3C, 0x3D, 0x3E, 0x3F,
    ];
    for opcode in opcodes {
        let mut machine = Machine::new(&[immediate(opcode, 0, 0, 0)])
            .with_status(0)
            .run(1);
        assert_eq!(machine.cop0(cop0::CAUSE), 2 << 28 | 11 << 2, "{opcode:#x}");
        assert_eq!(machine.cop0(cop0::EPC), CODE);
        assert_eq!(machine.cpu.pc(), VirtAddr(HANDLER));
    }
}

#[test]
fn a_cpu_reset_keeps_the_vfpu() {
    let mut machine = machine(&[mtv(2, 0), mfv(0)]).with(&[(2, 3)]).run(1);
    machine.cpu.reset();
    machine = machine.with_status(VFPU_ON);
    machine.cpu.set_pc(VirtAddr(CODE + 4));
    assert_eq!(machine.run(1).cpu.register(1), 3);
}

/// Runs `mtvc $3, $131`, `<branch> +2` and three instructions that each set a bit in `$4`.
fn instructions_after(branch_type: u32, condition: u32) -> u32 {
    let set_bit = |bit| immediate(0x0D, 4, 4, bit);
    let branch = immediate(COP2, branch_type, 8, 2);
    let program = [mtvc(3, 131), branch, set_bit(1), set_bit(2), set_bit(4)];
    let mut machine = machine(&program).with(&[(3, condition)]);
    while machine.cpu.pc() != VirtAddr(CODE + 20) {
        machine = machine.run(1);
    }
    machine.cpu.register(4)
}

#[test]
fn a_vfpu_branch_has_a_delay_slot() {
    assert_eq!(instructions_after(0, 0), 1 | 4, "bvf taken");
    assert_eq!(instructions_after(1, 1), 1 | 4, "bvt taken");
    assert_eq!(instructions_after(1, 0), 1 | 2 | 4, "bvt not taken");
    assert_eq!(instructions_after(3, 1), 1 | 4, "bvtl taken");
    assert_eq!(instructions_after(3, 0), 2 | 4, "bvtl not taken");
}
