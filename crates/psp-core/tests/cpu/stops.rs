use psp_core::{
    address::VirtAddr,
    cpu::{Cpu, Instruction, StopCause},
    processor::Processor,
};

use crate::{
    encode::{NOP, ori},
    machine::{CODE, Machine},
};

#[test]
fn the_cpu_starts_at_the_reset_vector() {
    let mut cpu = Cpu::new(Processor::Main);
    assert_eq!(cpu.pc(), VirtAddr(0xBFC0_0000));
    cpu.set_pc(VirtAddr(CODE));
    cpu.reset();
    assert_eq!(cpu.pc(), VirtAddr(0xBFC0_0000));
}

#[test]
fn an_unknown_instruction_stops_the_machine() {
    // The assembler has no name for these: opcode 0x3B, and functions 1, 0x28 and 0x3F.
    for word in [0xEC00_0000, 0x0000_0001, 0x0000_0028, 0x0000_003F] {
        let mut machine = Machine::new(&[NOP, word]).run(1);
        let stop = machine.cpu.step(&mut machine.bus).unwrap_err();
        assert_eq!(stop.pc, VirtAddr(CODE + 4));
        assert_eq!(stop.cause, StopCause::Unknown(Instruction(word)));
    }
}

#[test]
fn a_stop_is_readable() {
    let mut machine = Machine::new(&[1]);
    let stop = machine.cpu.step(&mut machine.bus).unwrap_err();
    let expected = "the CPU stopped at 0x88000000: unknown instruction 0x00000001";
    assert_eq!(stop.to_string(), expected);
}

#[test]
fn instructions_run_in_sequence() {
    let machine = Machine::new(&[ori(1, 0, 5), ori(1, 1, 8)]).run(2);
    assert_eq!(machine.cpu.register(1), 13);
    assert_eq!(machine.cpu.pc(), VirtAddr(CODE + 8));
}
