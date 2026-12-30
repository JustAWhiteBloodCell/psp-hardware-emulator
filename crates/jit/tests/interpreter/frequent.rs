//! Which blocks get machine code, and how much of the work the machine code does.

use crate::{
    encode::{NOP, immediate, jump},
    pair::{CODE, machine},
};
use jit::{Counts, Runner};
use psp_core::{
    access::Access,
    address::{PhysAddr, VirtAddr},
};
use std::sync::{Mutex, PoisonError};

const STEPS: u32 = 300_000;
/// The tests share the counts, because the report is a function without data.
static COUNTS: Mutex<Option<Counts>> = Mutex::new(None);
static ONE_TEST: Mutex<()> = Mutex::new(());

/// Runs a loop with 3 instructions, and gives the counts of the machine code.
fn counts_of_loop(least_runs: u32) -> Counts {
    let _only = ONE_TEST.lock().unwrap_or_else(PoisonError::into_inner);
    let mut machine = machine();
    let code = [immediate(0x09, 2, 2, 1), jump(2, CODE), NOP];
    for (at, word) in (CODE & 0x1FFF_FFFF..).step_by(4).zip(code) {
        machine.bus.write32(PhysAddr(at), word).unwrap();
    }
    machine.cpu.set_pc(VirtAddr(CODE));
    let report = |counts| *COUNTS.lock().unwrap() = Some(counts);
    let runner = Runner::new(least_runs).unwrap();
    machine
        .cpu
        .set_translator(Box::new(runner.with_report(report)));
    machine.run(&mut 0, STEPS.into()).unwrap();
    assert_eq!(machine.cpu.register(2), STEPS.div_ceil(3));
    drop(machine);
    COUNTS.lock().unwrap().take().unwrap()
}

#[test]
fn a_test_can_start_with_machine_code() {
    let counts = counts_of_loop(0);
    assert_eq!(counts.blocks, 1);
    assert!(
        counts.instructions > u64::from(STEPS) * 9 / 10,
        "{counts:?}"
    );
}

/// The loop goes back to the emulator only at its limits.
#[test]
fn a_block_continues_directly_in_the_next_one() {
    let counts = counts_of_loop(0);
    assert!(counts.starts < 100, "{counts:?}");
}

#[test]
fn a_rare_block_stays_in_the_interpreter() {
    let counts = counts_of_loop(STEPS);
    assert_eq!((counts.blocks, counts.instructions), (0, 0));
}

#[test]
fn a_frequent_block_gets_machine_code() {
    let counts = counts_of_loop(10);
    assert_eq!(counts.blocks, 1);
    assert!(
        counts.instructions > u64::from(STEPS) * 9 / 10,
        "{counts:?}"
    );
}
