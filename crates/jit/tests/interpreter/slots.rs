//! Blocks that end before a delay slot, and programs with many pages of code.

use crate::{
    encode::{NOP, immediate, jump, mfc0},
    pair::{CODE, Pair},
};
use jit::Runner;
use std::sync::atomic::{AtomicU64, Ordering};

const COUNT: u32 = 9;

fn add(value: u16) -> u32 {
    immediate(0x09, 2, 2, value)
}

/// The machine code does not have `mfc0`, so the interpreter continues in the slot.
#[test]
fn the_interpreter_does_the_slot_of_a_branch() {
    let target = CODE + 0x10;
    let equal = immediate(0x04, 4, 3, 3);
    let likely = immediate(0x14, 4, 3, 3);
    for branch in [jump(2, target), equal, likely] {
        for other in [0, 1] {
            let mut pair = Pair::new(&[branch, mfc0(8, COUNT), add(1), NOP, add(2), NOP]);
            pair.set(&[(2, 0), (3, 0), (4, other)]);
            let is_taken = branch == jump(2, target) || other == 0;
            let sum = pair.run(3);
            assert_eq!(sum, if is_taken { 2 } else { 1 }, "{branch:#x} {other}");
        }
    }
}

/// The timer is a device, so `step` must do the access in the slot, after the branch again.
#[test]
fn a_device_access_in_a_slot_goes_to_the_target_of_the_branch() {
    const TIMER: u32 = 0xBC60_0000;
    let target = CODE + 0x10;
    let equal = immediate(0x04, 0, 0, 3);
    for branch in [jump(2, target), equal] {
        let load = immediate(0x23, 5, 4, 0);
        let mut pair = Pair::new(&[branch, load, add(1), NOP, add(2), NOP]);
        pair.set(&[(2, 0), (4, TIMER)]);
        assert_eq!(pair.run(3), 2, "{branch:#x}");
    }
}

/// In an earlier version, memory kept the code of 512 pages, and a page could come back to the same
/// place with new code.
#[test]
fn a_page_that_comes_back_has_no_old_blocks() {
    const FIRST: u32 = 0x8840_0000;
    for others in 510..514 {
        let mut pair = Pair::new(&[]);
        pair.put(FIRST, &[add(1), add(1)]);
        for page in 1..=others {
            pair.put(FIRST + page * 0x1000, &[add(0), add(0)]);
        }
        for _ in 0..2 {
            pair.set(&[(2, 0)]);
            assert_eq!(pair.run_from(FIRST, 2), 2);
        }
        for page in 1..=others {
            pair.run_from(FIRST + page * 0x1000, 2);
        }
        pair.put(FIRST, &[add(5), add(5)]);
        // The first run only decodes the instructions again.
        for _ in 0..3 {
            pair.set(&[(2, 0)]);
            assert_eq!(pair.run_from(FIRST, 2), 10, "{others} pages");
        }
    }
}

/// A real mission does this. The JIT was then slower than the interpreter, because it translated the
/// same pages again and again.
#[test]
fn many_pages_of_code_get_only_one_translation() {
    static BLOCKS: AtomicU64 = AtomicU64::new(0);
    const FIRST: u32 = 0x8840_0000;
    const PAGES: u32 = 1500;
    const ROUNDS: u32 = 5;
    let runner = Runner::new(0).unwrap();
    let runner = runner.with_report(|counts| BLOCKS.store(counts.blocks, Ordering::Relaxed));
    let mut pair = Pair::new(&[]);
    pair.machines[0].cpu.set_translator(Box::new(runner));
    for page in 0..PAGES {
        let next = FIRST + (page + 1) % PAGES * 0x1000;
        pair.put(FIRST + page * 0x1000, &[jump(2, next), add(1)]);
    }
    pair.set(&[(2, 0)]);
    let steps = 2 * u64::from(PAGES * ROUNDS);
    assert_eq!(pair.run_from(FIRST, steps), PAGES * ROUNDS);
    drop(pair);
    assert_eq!(BLOCKS.load(Ordering::Relaxed), u64::from(PAGES));
}

/// The run ends in the middle of the block, so the interpreter does its first instructions.
#[test]
fn a_run_that_is_shorter_than_the_block() {
    for steps in 1..=8 {
        let mut pair = Pair::new(&[add(1); 8]);
        pair.set(&[(2, 0)]);
        assert_eq!(u64::from(pair.run(steps)), steps);
    }
}
