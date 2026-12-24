use psp_core::address::VirtAddr;

use crate::{
    encode::{ERET, HALT, NOP, jump, mtc0, mtic},
    machine::{CODE, HANDLER, Machine, cop0},
};

const ENABLE: u32 = 1;
const EXCEPTION_LEVEL: u32 = 2;
const ERROR_LEVEL: u32 = 4;
const SOFTWARE_MASK: u32 = 1 << 8;
const CONTROLLER_MASK: u32 = 1 << 10;
const TIMER_MASK: u32 = 1 << 15;

/// Turns on the interrupt switch with the first instruction.
fn machine(status: u32, program: &[u32]) -> Machine {
    let program = [&[mtic(1)], program].concat();
    let machine = Machine::new(&program).with_status(status);
    machine.with(&[(1, 1)]).run(1)
}

fn is_in_handler(machine: &Machine) -> bool {
    machine.cpu.pc() == VirtAddr(HANDLER)
}

#[test]
fn the_controller_interrupts_the_program() {
    let mut machine = machine(ENABLE | CONTROLLER_MASK, &[NOP]);
    machine.cpu.set_interrupt(true);
    machine = machine.run(1);
    assert!(is_in_handler(&machine));
    assert_eq!(machine.cop0(cop0::EPC), CODE + 4, "the next instruction");
    assert_eq!(machine.cop0(cop0::CAUSE), CONTROLLER_MASK);
    machine.cpu.set_interrupt(false);
    assert_eq!(machine.cop0(cop0::CAUSE), 0, "the signal is not kept");
}

#[test]
fn each_condition_can_stop_an_interrupt() {
    let on = ENABLE | CONTROLLER_MASK;
    let blocked = [
        CONTROLLER_MASK,
        ENABLE | TIMER_MASK,
        on | EXCEPTION_LEVEL,
        on | ERROR_LEVEL,
    ];
    for status in blocked {
        let mut machine = machine(status, &[NOP]);
        machine.cpu.set_interrupt(true);
        assert!(!is_in_handler(&machine.run(1)), "{status:#x}");
    }
    let mut switched_off = Machine::new(&[NOP]).with_status(on);
    switched_off.cpu.set_interrupt(true);
    assert!(!is_in_handler(&switched_off.run(1)));
}

/// The kernel does this in its interrupt handler.
#[test]
fn the_switch_permits_a_nested_interrupt() {
    let mut machine = Machine::new(&[mtic(1), NOP]).with_status(CONTROLLER_MASK);
    machine.cpu.set_interrupt(true);
    assert!(is_in_handler(&machine.with(&[(1, 1)]).run(2)));
}

/// The kernel does this at the end of its interrupt handler.
#[test]
fn a_handler_that_turns_the_switch_off_gets_the_next_interrupt() {
    let mut machine = machine(ENABLE | CONTROLLER_MASK, &[NOP, NOP]);
    let old_status = ENABLE | CONTROLLER_MASK | EXCEPTION_LEVEL;
    let handler = [mtic(0), mtc0(2, cop0::STATUS), ERET];
    for (address, word) in (HANDLER..).step_by(4).zip(handler) {
        machine.store(address, word);
    }
    machine.cpu.set_interrupt(true);
    machine = machine.with(&[(2, old_status)]).run(1);
    machine.cpu.set_interrupt(false);
    machine = machine.run(3);
    assert_eq!(machine.cpu.pc(), VirtAddr(CODE + 4));
    machine.cpu.set_interrupt(true);
    assert!(is_in_handler(&machine.run(1)));
}

#[test]
fn an_interrupt_in_a_delay_slot_returns_to_the_branch() {
    let mut machine = machine(ENABLE | CONTROLLER_MASK, &[jump(2, CODE), NOP]).run(1);
    machine.cpu.set_interrupt(true);
    machine = machine.run(1);
    assert_eq!(machine.cop0(cop0::EPC), CODE + 4);
    assert_eq!(machine.cop0(cop0::CAUSE), 1 << 31 | CONTROLLER_MASK);
}

#[test]
fn a_program_can_start_a_software_interrupt() {
    let mut machine = Machine::new(&[mtic(1), NOP]);
    machine.set_cop0(cop0::CAUSE, SOFTWARE_MASK);
    machine = machine.with_status(ENABLE | SOFTWARE_MASK).with(&[(1, 1)]);
    assert!(is_in_handler(&machine.run(2)));
}

#[test]
fn the_timer_interrupts_when_count_is_equal_to_compare() {
    let mut machine = Machine::new(&[NOP; 8]);
    machine.set_cop0(cop0::COMPARE, 100);
    machine.set_cop0(cop0::COUNT, 96);
    machine = machine.run(2);
    assert_eq!(machine.cop0(cop0::CAUSE), 0, "this read is the third step");
    assert_eq!(machine.cop0(cop0::CAUSE), TIMER_MASK);
    machine.set_cop0(cop0::COMPARE, 100);
    assert_eq!(machine.cop0(cop0::CAUSE), 0, "a write to Compare clears it");
}

#[test]
fn halt_waits_for_an_interrupt() {
    let mut machine = machine(ENABLE | CONTROLLER_MASK, &[HALT, NOP]).run(5);
    assert_eq!(machine.cpu.pc(), VirtAddr(CODE + 8));
    machine.cpu.set_interrupt(true);
    machine = machine.run(1);
    assert!(is_in_handler(&machine));
    assert_eq!(machine.cop0(cop0::EPC), CODE + 8);
}

#[test]
fn the_timer_continues_during_a_halt() {
    let mut machine = Machine::new(&[mtic(1), HALT, NOP]);
    machine.set_cop0(cop0::COMPARE, 100);
    machine.set_cop0(cop0::COUNT, 80);
    machine = machine.with_status(ENABLE | TIMER_MASK);
    machine = machine.with(&[(1, 1)]).run(10);
    assert!(!is_in_handler(&machine));
    machine = machine.run(20);
    assert_eq!(machine.cop0(cop0::EPC), CODE + 8);
}

#[test]
fn a_halt_with_the_switch_off_also_ends() {
    let mut machine = Machine::new(&[HALT, NOP]).with_status(CONTROLLER_MASK);
    machine = machine.run(3);
    assert_eq!(machine.cpu.pc(), VirtAddr(CODE + 4));
    machine.cpu.set_interrupt(true);
    assert_eq!(machine.run(1).cpu.pc(), VirtAddr(CODE + 8));
}
