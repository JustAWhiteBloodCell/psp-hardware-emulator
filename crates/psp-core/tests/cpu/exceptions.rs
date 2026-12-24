use psp_core::{
    address::VirtAddr,
    cpu::{Exception, Instruction, StopCause},
};

use crate::{
    encode::{ERET, NOP, SYSCALL, immediate, jump, mfc0, ori, special},
    machine::{CODE, DATA, HANDLER, Machine, cop0},
};

const KERNEL: u32 = 0;
const USER: u32 = 0x10;
const EXCEPTION_LEVEL: u32 = 2;
const ERROR_LEVEL: u32 = 4;
const IN_DELAY_SLOT: u32 = 0x8000_0000;

fn cause_after(status: u32, program: &[u32]) -> u32 {
    let mut machine = Machine::new(program).with_status(status).run(1);
    assert_eq!(machine.cpu.pc(), VirtAddr(HANDLER));
    assert_eq!(machine.cop0(cop0::EPC), CODE);
    assert_eq!(machine.cop0(cop0::STATUS), status | EXCEPTION_LEVEL);
    machine.cop0(cop0::CAUSE)
}

#[test]
fn an_exception_goes_to_the_handler() {
    let add = special(0x20, 1, 2, 2, 0);
    let mut machine = Machine::new(&[add]).with_status(KERNEL);
    machine = machine.with(&[(2, 0x7FFF_FFFF)]).run(1);
    assert_eq!(machine.cpu.pc(), VirtAddr(HANDLER));
    assert_eq!(machine.cop0(cop0::CAUSE), 12 << 2);
    assert_eq!(cause_after(KERNEL, &[0x0D]), 9 << 2, "break");
}

#[test]
fn a_syscall_gives_its_code_times_4() {
    let syscall = 0x2001 << 6 | SYSCALL;
    assert_eq!(cause_after(KERNEL, &[syscall]), 8 << 2);
    let mut machine = Machine::new(&[syscall]).with_status(KERNEL).run(1);
    assert_eq!(machine.cop0(cop0::SYSCALL_CODE), 0x8004);
}

#[test]
fn an_address_error_gives_the_address() {
    for (opcode, code) in [(0x23, 4), (0x2B, 5)] {
        let program = [immediate(opcode, 1, 2, 2)];
        let mut machine = Machine::new(&program).with_status(KERNEL);
        machine = machine.with(&[(2, DATA)]).run(1);
        assert_eq!(machine.cop0(cop0::CAUSE), code << 2);
        assert_eq!(machine.cop0(cop0::BAD_ADDRESS), DATA + 2);
    }
}

#[test]
fn an_exception_in_a_delay_slot_gives_the_address_of_the_branch() {
    let jump = jump(2, DATA);
    let not_taken = immediate(0x05, 0, 0, 4);
    for branch in [jump, not_taken] {
        let mut machine = Machine::new(&[branch, SYSCALL]).with_status(KERNEL);
        machine = machine.run(2);
        assert_eq!(machine.cop0(cop0::EPC), CODE);
        assert_eq!(machine.cop0(cop0::CAUSE), IN_DELAY_SLOT | 8 << 2);
        machine.store(HANDLER, NOP);
        assert_eq!(machine.run(1).cpu.pc(), VirtAddr(HANDLER + 4));
    }
}

#[test]
fn a_second_exception_keeps_the_first_return_address() {
    let mut machine = Machine::new(&[SYSCALL]).with_status(EXCEPTION_LEVEL);
    machine.set_cop0(cop0::EPC, 0x1234);
    machine = machine.run(1);
    assert_eq!(machine.cop0(cop0::EPC), 0x1234);
    assert_eq!(machine.cop0(cop0::CAUSE), 8 << 2);
}

#[test]
fn eret_returns_from_an_exception_or_an_error() {
    // A console gave these results: the return address and the status after it.
    let (epc, error_epc) = (CODE + 0x40, CODE + 0x80);
    let cases = [
        (EXCEPTION_LEVEL, epc, 0),
        (ERROR_LEVEL, error_epc, 0),
        (EXCEPTION_LEVEL | ERROR_LEVEL, error_epc, EXCEPTION_LEVEL),
    ];
    for (status, target, status_after) in cases {
        let mut machine = Machine::new(&[ERET, ori(3, 0, 1)]).with_status(status);
        machine.set_cop0(cop0::EPC, epc);
        machine.set_cop0(cop0::ERROR_EPC, error_epc);
        machine = machine.run(1);
        assert_eq!(machine.cpu.pc(), VirtAddr(target));
        assert_eq!(machine.cop0(cop0::STATUS), status_after);
        assert_eq!(machine.run(1).cpu.register(3), 0, "no delay slot");
    }
}

#[test]
fn eret_removes_the_link_of_a_linked_load() {
    let program = [immediate(0x30, 3, 2, 0), ERET];
    let mut machine = Machine::new(&program).with_status(EXCEPTION_LEVEL);
    machine.set_cop0(cop0::EPC, CODE + 0x40);
    machine.store(CODE + 0x40, immediate(0x38, 4, 2, 0));
    machine = machine.with(&[(2, DATA), (4, 9)]).run(3);
    assert_eq!((machine.cpu.register(4), machine.load(DATA)), (0, 0));
}

#[test]
fn user_mode_cannot_use_kernel_addresses() {
    for (opcode, code) in [(0x23, 4), (0x2B, 5), (0x20, 4), (0x22, 4)] {
        // The program itself must be at a user address.
        let mut machine = Machine::new(&[immediate(opcode, 1, 2, 0)]).with_status(USER);
        machine.cpu.set_pc(VirtAddr(CODE & 0x1FFF_FFFF));
        machine = machine.with(&[(2, DATA)]).run(1);
        assert_eq!(machine.cop0(cop0::CAUSE), code << 2, "{opcode:#x}");
        assert_eq!(machine.cop0(cop0::BAD_ADDRESS), DATA);
    }
}

#[test]
fn user_mode_cannot_run_code_at_a_kernel_address() {
    let mut machine = Machine::new(&[NOP]).with_status(USER).run(1);
    assert_eq!(machine.cop0(cop0::CAUSE), 4 << 2);
    assert_eq!(machine.cop0(cop0::BAD_ADDRESS), CODE);
}

#[test]
fn user_mode_cannot_use_cop0() {
    let mut machine = Machine::new(&[mfc0(1, cop0::STATUS)]).with_status(USER);
    machine.cpu.set_pc(VirtAddr(CODE & 0x1FFF_FFFF));
    machine = machine.run(1);
    assert_eq!(machine.cop0(cop0::CAUSE), 11 << 2);
}

#[test]
fn a_coprocessor_that_is_off_gives_its_number() {
    // The first instructions are for the FPU, and the others are for the VFPU.
    for (opcode, number) in [(0x11, 1), (0x31, 1), (0x39, 1), (0x12, 2), (0x36, 2)] {
        let instruction = immediate(opcode, 0, 0, 0);
        let cause = cause_after(KERNEL, &[instruction]);
        assert_eq!(cause, number << 28 | 11 << 2, "{opcode:#x}");
    }
}

#[test]
fn a_vfpu_instruction_stops_the_machine_when_the_vfpu_is_on() {
    for opcode in [0x12, 0x36, 0x3E] {
        let instruction = immediate(opcode, 0, 0, 0);
        let mut machine = Machine::new(&[instruction]).with_status(1 << 30);
        let unknown = StopCause::Unknown(Instruction(instruction));
        assert_eq!(machine.stop(), unknown, "{opcode:#x}");
    }
}

#[test]
fn an_exception_before_the_firmware_has_a_handler_stops_the_machine() {
    let mut machine = Machine::new(&[SYSCALL]);
    assert_eq!(machine.stop(), StopCause::Exception(Exception::Syscall));
}
