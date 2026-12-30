//! The FPU and the VFPU between instructions of the fast part. `step` does their instructions.

#[path = "../fpu_program/mod.rs"]
mod fpu_program;
#[path = "../vfpu_program/mod.rs"]
pub mod vfpu_program;

use crate::{
    encode::{ERET, NOP, immediate, jump, mfc0, mtc0},
    pair::{CODE, DATA, Pair},
};
use fpu_program::{COMPARE, branch, convert_word, single, transfer};
use psp_core::address::VirtAddr;
use vfpu_program::{QUAD, SINGLE, mfv, mtv, vmmov, vmov, vpfxd, vpfxs, vpfxt};

pub const LWC1: u32 = 0x31;
pub const SWC1: u32 = 0x39;
pub const LV_S: u32 = 0x32;
pub const SV_S: u32 = 0x3A;
pub const LV_Q: u32 = 0x36;
pub const SV_Q: u32 = 0x3E;
const STATUS: u32 = 12;
const CAUSE: u32 = 13;
const EBASE: u32 = 25;
pub const EPC: u32 = 14;
/// User mode, and the exception level that `eret` ends.
pub const USER_PROGRAM: u32 = 1 << 4 | 1 << 1;
pub const BOTH_ON: u32 = 3 << 29;
const WORDS: [u32; 8] = [
    0x3F80_0000,
    0xC049_0FDB,
    0x7F7F_FFFF,
    0x0000_0001,
    0x7FC0_0000,
    0,
    0x8000_0000,
    0x4B00_0001,
];

/// Counts the exceptions in register 20 and continues after the instruction.
fn handler() -> Vec<u32> {
    vec![
        immediate(0x09, 20, 20, 1),
        mfc0(21, CAUSE),
        mfc0(22, EPC),
        immediate(0x09, 22, 22, 4),
        mtc0(22, EPC),
        ERET,
    ]
}

/// Register 9 has the address of the data.
pub fn pair(status: u32, program: &[u32]) -> Pair {
    let handler_at = DATA + 0x1000;
    let mut pair = Pair::new(&[mtc0(3, EBASE), mtc0(4, STATUS), jump(2, CODE + 0x40), NOP]);
    pair.put(handler_at, &handler());
    pair.put(CODE + 0x40, program);
    pair.put(DATA, &WORDS);
    pair.set(&[(3, handler_at), (4, status), (9, DATA)]);
    pair
}

/// Runs the program and compares also the registers of the FPU and the VFPU.
pub fn compare(status: u32, program: &[u32]) -> Pair {
    let mut pair = pair(status, program);
    pair.run(4 + program.len() as u64 + 12);
    pair.compare_saved_states();
    pair
}

pub fn data(opcode: u32, register: u32, offset: u16) -> u32 {
    immediate(opcode, register, 9, offset)
}

#[test]
fn each_calculation_of_the_fpu() {
    let functions = (0x00..=0x07).chain(0x0C..=0x0F).chain([0x24]);
    let functions = functions.chain(COMPARE..=0x3F).map(single);
    let mut program = Vec::new();
    for (count, instruction) in functions.chain([convert_word()]).enumerate() {
        let [first, second] = [count % 8, (count * 3 + 1) % 8].map(|word| word as u16 * 4);
        program.extend([data(LWC1, 0, first), data(LWC1, 1, second), instruction]);
        program.extend([data(SWC1, 2, 0x20), transfer(0, 2), transfer(2, 31)]);
    }
    compare(BOTH_ON, &program);
}

/// `ctc1` permits the exceptions, so some calculations start the handler.
#[test]
fn an_exception_of_the_fpu_occurs_one_time() {
    let divide = single(fpu_program::DIV);
    let program = [
        immediate(0x0D, 2, 0, 0x0F80),
        transfer(6, 31),
        data(LWC1, 0, 0),
        data(LWC1, 1, 20),
        divide,
        transfer(2, 31),
    ];
    let pair = compare(BOTH_ON, &program);
    assert_eq!(pair.machines[0].cpu.register(20), 1);
}

/// `mfc1`, `mtc1` and a calculation, also in the slot of a branch of the FPU.
#[test]
fn a_calculation_in_a_delay_slot() {
    for slot in [single(0), transfer(0, 0), transfer(4, 5), transfer(2, 31)] {
        for branch_type in 0..4 {
            let branch = branch(branch_type) & !0xFFFF | 2;
            let move_result = transfer(0, 2);
            let program = [data(LWC1, 0, 0), data(LWC1, 1, 28), branch, slot, NOP];
            let program = [&program[..], &[move_result, slot]].concat();
            compare(BOTH_ON, &program);
        }
    }
}

#[test]
fn each_branch_of_the_fpu() {
    for branch_type in 0..4 {
        for function in [COMPARE, COMPARE + 15] {
            let branch = branch(branch_type) & !0xFFFF | 2;
            let add = |value| immediate(0x09, 2, 2, value);
            compare(BOTH_ON, &[single(function), branch, add(1), add(2), add(4)]);
        }
    }
}

#[test]
fn the_vfpu_calculates_and_uses_its_prefixes() {
    const VADD: u32 = 0x6000_0000;
    let add = VADD | QUAD | 1 << 16 | 2;
    let program = [
        data(LV_Q, 0, 0),
        data(LV_Q, 1, 16),
        add,
        vpfxs(0x1B),
        vpfxt(0xF40D),
        vpfxd(0x100),
        add,
        add,
        vmov(SINGLE, 0x45, 0x21),
        vmmov(QUAD, 8, 0),
        mfv(0x22) | 2 << 16,
        mtv(0x7F) | 2 << 16,
        // The row, and not the column.
        data(SV_Q, 0, 0x20 | 1),
        data(SV_Q, 2, 0x30),
        // The registers S003 and S303.
        data(LV_S, 0, 4 | 3),
        data(SV_S, 12, 0x40 | 3),
    ];
    let pair = compare(BOTH_ON, &program);
    assert_ne!(pair.machines[0].cpu.register(2), 0);
}

/// Each instruction for a coprocessor that is off starts the handler. The other one can be on.
#[test]
fn a_coprocessor_that_is_off_gives_an_exception() {
    const FPU_ON: u32 = 1 << 29;
    const VFPU_ON: u32 = 1 << 30;
    let fpu = [single(0), data(LWC1, 0, 0), data(SWC1, 0, 0x20)];
    let vfpu = [vmov(QUAD, 0, 1), data(LV_S, 0, 0), data(SV_S, 0, 0x20)];
    let quads = [data(LV_Q, 0, 0), data(SV_Q, 0, 0x20)];
    let fpu = fpu.map(|instruction| (instruction, VFPU_ON));
    let vfpu = vfpu.into_iter().chain(quads);
    let vfpu = vfpu.map(|instruction| (instruction, FPU_ON));
    for (instruction, other) in fpu.into_iter().chain(vfpu) {
        for status in [0, other] {
            let mut pair = pair(status, &[instruction, instruction]);
            pair.run(4 + 2 * 7);
            assert_eq!(pair.machines[0].cpu.register(20), 2, "{instruction:#x}");
            pair.compare_saved_states();
        }
    }
}

/// The prefix makes the instruction unknown, and it is gone after the instruction.
#[test]
fn an_unknown_instruction_of_the_vfpu_stops_the_machine() {
    // `vmfvc` permits no prefix.
    let instruction = 0xD050_8000;
    let mut pair = pair(BOTH_ON, &[vpfxs(0x1B), instruction, NOP]);
    let [fast, slow] = &mut pair.machines;
    let mut step = 0;
    let stop = fast.run(&mut step, 50).unwrap_err();
    assert_eq!(step, 5);
    (0..step).for_each(|_| slow.step().unwrap());
    assert_eq!(slow.step().unwrap_err(), stop);
}

/// `sv.q` writes four words, and each of them can be code.
#[test]
fn a_store_of_four_words_changes_the_code() {
    let place = 0x8800_2010;
    let add = |value| immediate(0x09, 2, 2, value);
    let mut pair = pair(
        BOTH_ON,
        &[data(LV_Q, 0, 0x50), immediate(SV_Q, 0, 10, 0), NOP],
    );
    pair.put(DATA + 0x50, &[add(0x10), add(0x20), add(0x40), add(0x80)]);
    pair.put(place, &[add(1); 4]);
    pair.set(&[(10, place)]);
    assert_eq!(pair.run_from(place, 4), 4);
    pair.set(&[(2, 0)]);
    pair.each(|machine| machine.cpu.set_pc(VirtAddr(CODE)));
    pair.run(7);
    assert_eq!(pair.run_from(place, 4), 0xF0);
}
