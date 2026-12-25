//! The connection between the CPU and the FPU. The FPU has its own tests.

use psp_core::{
    address::VirtAddr,
    cpu::{Instruction, StopCause},
};

use crate::{
    encode::{NOP, immediate, ori},
    machine::{CODE, DATA, HANDLER, Machine, cop0},
};

const FPU_ON: u32 = 1 << 29;
const EXCEPTION_LEVEL: u32 = 2;
const CONDITION: u32 = 1 << 23;
const DIVIDE_BY_ZERO: u32 = 0x8000 | 1 << 10;

const COP1: u32 = 0x11;
const LWC1: u32 = 0x31;
const SWC1: u32 = 0x39;

/// `mfc1`, `mtc1` and `ctc1` are the moves 0, 4 and 6.
fn transfer(move_type: u32, rt: u32, register: u32) -> u32 {
    immediate(COP1, rt, move_type, (register << 11) as u16)
}

/// `bc1f`, `bc1t`, `bc1fl` and `bc1tl` are the types 0 to 3.
fn branch(branch_type: u32, offset: i16) -> u32 {
    immediate(COP1, branch_type, 8, offset as u16)
}

fn machine(program: &[u32]) -> Machine {
    Machine::new(program).with_status(FPU_ON)
}

#[test]
fn values_move_through_the_fpu() {
    // add.s $f2, $f0, $f1
    let add = COP1 << 26 | 0x10 << 21 | 1 << 16 | 2 << 6;
    let program = [transfer(4, 2, 0), transfer(4, 3, 1), add, transfer(0, 1, 2)];
    let registers = [(2, 0x3F80_0000), (3, 0x4000_0000)];
    let result = machine(&program).with(&registers).run(4);
    assert_eq!(result.cpu.register(1), 0x4040_0000);
}

#[test]
fn lwc1_and_swc1_use_the_memory() {
    let program = [immediate(LWC1, 31, 2, 8), immediate(SWC1, 31, 2, 0xFFFC)];
    let mut machine = machine(&program).with(&[(2, DATA + 4)]);
    machine.store(DATA + 12, 0x7F80_0001);
    machine = machine.run(2);
    assert_eq!(machine.load(DATA), 0x7F80_0001);
}

#[test]
fn an_address_that_is_not_aligned_gives_an_exception() {
    for (opcode, code) in [(LWC1, 4), (SWC1, 5)] {
        let program = [immediate(opcode, 0, 2, 2)];
        let mut machine = machine(&program).with(&[(2, DATA)]).run(1);
        assert_eq!(machine.cop0(cop0::CAUSE), code << 2);
        assert_eq!(machine.cop0(cop0::BAD_ADDRESS), DATA + 2);
    }
}

/// Gives `$1`: 1 for the delay slot, 2 for the next instruction and 4 for the target.
fn instructions_after(branch_type: u32, status: u32) -> u32 {
    let program = [
        transfer(6, 2, 31),
        NOP,
        branch(branch_type, 2),
        ori(1, 1, 1),
        ori(1, 1, 2),
        ori(1, 1, 4),
    ];
    let mut machine = machine(&program).with(&[(2, status)]);
    while machine.cpu.pc() != VirtAddr(CODE + 24) {
        machine = machine.run(1);
    }
    machine.cpu.register(1)
}

#[test]
fn a_branch_goes_to_its_target_after_the_delay_slot() {
    assert_eq!(instructions_after(0, 0), 1 | 4, "bc1f");
    assert_eq!(instructions_after(1, CONDITION), 1 | 4, "bc1t");
    assert_eq!(instructions_after(2, 0), 1 | 4, "bc1fl");
    assert_eq!(instructions_after(3, CONDITION), 1 | 4, "bc1tl");
}

#[test]
fn only_a_likely_branch_skips_its_delay_slot() {
    assert_eq!(instructions_after(0, CONDITION), 1 | 2 | 4, "bc1f");
    assert_eq!(instructions_after(1, 0), 1 | 2 | 4, "bc1t");
    assert_eq!(instructions_after(2, CONDITION), 2 | 4, "bc1fl");
    assert_eq!(instructions_after(3, 0), 2 | 4, "bc1tl");
}

#[test]
fn an_fpu_exception_goes_to_the_handler() {
    let mut machine = machine(&[transfer(6, 2, 31)]).with(&[(2, DIVIDE_BY_ZERO)]);
    machine = machine.run(1);
    assert_eq!(machine.cpu.pc(), VirtAddr(HANDLER));
    assert_eq!(machine.cop0(cop0::CAUSE), 15 << 2);
    assert_eq!(machine.cop0(cop0::EPC), CODE);
    assert_eq!(machine.cop0(cop0::STATUS), FPU_ON | EXCEPTION_LEVEL);
}

#[test]
fn an_unknown_fpu_instruction_stops_the_machine() {
    // add.d
    let word = COP1 << 26 | 0x11 << 21;
    let cause = machine(&[word]).stop();
    assert_eq!(cause, StopCause::Unknown(Instruction(word)));
}

#[test]
fn a_cpu_reset_keeps_the_fpu() {
    let read_status = transfer(2, 1, 31);
    let program = [transfer(6, 2, 31), read_status, read_status];
    let mut machine = machine(&program).with(&[(2, 3)]).run(2);
    assert_eq!(machine.cpu.register(1), 3);
    machine.cpu.reset();
    machine = machine.with_status(FPU_ON);
    machine.cpu.set_pc(VirtAddr(CODE + 8));
    machine.cpu.set_register(1, 0);
    assert_eq!(machine.run(1).cpu.register(1), 3);
}
