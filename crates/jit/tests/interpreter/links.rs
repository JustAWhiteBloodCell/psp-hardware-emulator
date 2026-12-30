//! A block that continues directly in a block of a different page, whose code changes.

use crate::{
    encode::{immediate, jump, special},
    pair::{CODE, Pair},
};
use jit::Runner;
use psp_core::saved_state::Origin;
use std::sync::atomic::{AtomicU64, Ordering};

/// The two blocks are in different pages, so a change of the second one keeps the first one.
const FIRST: u32 = 0x8840_0000;
const SECOND: u32 = 0x8850_0000;
const ROUNDS: u32 = 20;
const STEPS: u64 = 5 * ROUNDS as u64;

fn add(value: u16) -> u32 {
    immediate(0x09, 2, 2, value)
}

fn jump_to_register(register: u32) -> u32 {
    special(0x08, 0, register, 0, 0)
}

/// `start` goes to the second page. The two pages are a loop.
fn compare(start: u32) {
    let mut pair = Pair::new(&[]);
    pair.put(FIRST, &[start, add(1)]);
    pair.put(SECOND, &[add(1), jump_to_register(6), add(1)]);
    pair.set(&[(2, 0), (5, SECOND), (6, FIRST)]);
    assert_eq!(pair.run_from(FIRST, STEPS), 3 * ROUNDS);
    for value in [10, 20] {
        pair.put(SECOND, &[add(value)]);
        pair.set(&[(2, 0)]);
        let sum = pair.run_from(FIRST, STEPS);
        assert_eq!(sum, (2 + u32::from(value)) * ROUNDS, "{start:#x}");
    }
}

#[test]
fn a_direct_link_does_not_go_to_old_code() {
    compare(jump(2, SECOND));
}

#[test]
fn a_jump_to_a_register_does_not_go_to_old_code() {
    compare(jump_to_register(5));
}

/// The code of the second page changes during the run, and the loop continues.
#[test]
fn a_store_in_the_loop_changes_the_linked_block() {
    let store = immediate(0x2B, 7, 5, 0);
    let mut pair = Pair::new(&[store, jump(2, SECOND), add(1)]);
    pair.put(SECOND, &[add(1), jump_to_register(6), add(1)]);
    pair.set(&[(2, 0), (5, SECOND), (6, CODE), (7, add(1))]);
    pair.run(STEPS);
    pair.set(&[(7, add(30))]);
    pair.run(STEPS);
}

/// Each new block is over the limit, so its links to the other one and its entry are in released
/// memory.
#[test]
fn full_memory_removes_all_code() {
    static RESTARTS: AtomicU64 = AtomicU64::new(0);
    let runner = Runner::new(0).unwrap().with_most_code(1);
    let runner = runner.with_report(|counts| RESTARTS.store(counts.restarts, Ordering::Relaxed));
    let mut pair = Pair::new(&[]);
    pair.machines[0].cpu.set_translator(Box::new(runner));
    pair.put(FIRST, &[jump(2, SECOND), add(1)]);
    pair.put(SECOND, &[add(1), jump_to_register(6), add(1)]);
    pair.set(&[(2, 0), (6, FIRST)]);
    assert_eq!(pair.run_from(FIRST, STEPS), 3 * ROUNDS);
    drop(pair);
    assert!(RESTARTS.load(Ordering::Relaxed) >= u64::from(ROUNDS));
}

/// The two blocks fit, and the code of a changed block stays until the restart.
#[test]
fn many_changes_of_the_code_fill_the_memory() {
    static RESTARTS: AtomicU64 = AtomicU64::new(0);
    let runner = Runner::new(0).unwrap().with_most_code(16 << 12);
    let runner = runner.with_report(|counts| RESTARTS.store(counts.restarts, Ordering::Relaxed));
    let mut pair = Pair::new(&[]);
    pair.machines[0].cpu.set_translator(Box::new(runner));
    pair.put(FIRST, &[jump(2, SECOND), add(1)]);
    pair.put(SECOND, &[add(1), jump_to_register(6), add(1)]);
    pair.set(&[(6, FIRST)]);
    for value in 1..60 {
        pair.put(SECOND, &[add(value)]);
        pair.set(&[(2, 0)]);
        let sum = pair.run_from(FIRST, STEPS);
        assert_eq!(sum, (2 + u32::from(value)) * ROUNDS);
    }
    drop(pair);
    let restarts = RESTARTS.load(Ordering::Relaxed);
    assert!((2..20).contains(&restarts), "{restarts}");
}

/// Twelve pages, each with a direct jump to the next one. The limit comes between two linked blocks,
/// in one run of the machine code, and at a different place in each round.
#[test]
fn full_memory_inside_a_chain_of_links() {
    static COUNTS: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
    const PAGES: u32 = 12;
    let runner = Runner::new(0).unwrap().with_most_code(7 << 12);
    let runner = runner.with_report(|counts| {
        COUNTS[0].store(counts.restarts, Ordering::Relaxed);
        COUNTS[1].store(counts.blocks, Ordering::Relaxed);
    });
    let mut pair = Pair::new(&[]);
    pair.machines[0].cpu.set_translator(Box::new(runner));
    let page = |number: u32| FIRST + number % PAGES * 0x1000;
    for number in 0..PAGES {
        pair.put(page(number), &[jump(2, page(number + 1)), add(1 << number)]);
    }
    pair.set(&[(2, 0)]);
    let sum = pair.run_from(FIRST, u64::from(2 * PAGES * ROUNDS));
    assert_eq!(sum, ((1 << PAGES) - 1) * ROUNDS);
    drop(pair);
    let [restarts, blocks] = COUNTS.each_ref().map(|count| count.load(Ordering::Relaxed));
    // Some blocks had a link to the next one before each restart.
    assert!(
        restarts >= 2 && blocks >= 4 * restarts,
        "{restarts} {blocks}"
    );
}

/// The first block stays in use, and the other one stays in the interpreter.
#[test]
fn the_host_refuses_memory_or_code_during_a_run() {
    static WARNINGS: AtomicU64 = AtomicU64::new(0);
    static COUNTS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
    for refused in [Runner::with_refused_memory, Runner::with_refused_code] {
        WARNINGS.store(0, Ordering::Relaxed);
        let runner = refused(0).unwrap().with_warning(|_| {
            WARNINGS.fetch_add(1, Ordering::Relaxed);
        });
        let runner = runner.with_report(|counts| {
            for (place, count) in COUNTS.iter().zip([counts.blocks, counts.starts]) {
                place.store(count, Ordering::Relaxed);
            }
        });
        let mut pair = Pair::new(&[]);
        pair.machines[0].cpu.set_translator(Box::new(runner));
        pair.put(FIRST, &[jump(2, SECOND), add(1)]);
        pair.put(SECOND, &[add(1), jump_to_register(6), add(1)]);
        pair.set(&[(6, FIRST)]);
        assert_eq!(pair.run_from(FIRST, STEPS), 3 * ROUNDS);
        drop(pair);
        let [blocks, starts] = [0, 1].map(|place| COUNTS[place].load(Ordering::Relaxed));
        assert_eq!((WARNINGS.load(Ordering::Relaxed), blocks), (1, 1));
        assert!(starts > 1, "{starts}");
    }
}

/// The old block stays in use. The changed block and each new one stay in the interpreter.
#[test]
fn the_host_refuses_memory_for_a_restart() {
    static WARNINGS: AtomicU64 = AtomicU64::new(0);
    static COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    // The first page has the code that starts a block, so the first block is over the limit.
    let runner = Runner::new(0).unwrap().with_most_code(1 << 12);
    let runner = runner
        .with_refused_restarts()
        .with_warning(|text| {
            assert_eq!(
                text,
                "the host refuses executable memory for more machine code. The old code stays in \
                 use, and new blocks use the interpreter"
            );
            WARNINGS.fetch_add(1, Ordering::Relaxed);
        })
        .with_report(|counts| {
            let counts = [counts.blocks, counts.restarts, counts.starts];
            for (place, count) in COUNTS.iter().zip(counts) {
                place.store(count, Ordering::Relaxed);
            }
        });
    let mut pair = Pair::new(&[]);
    pair.machines[0].cpu.set_translator(Box::new(runner));
    pair.put(FIRST, &[jump(2, SECOND), add(1)]);
    pair.put(SECOND, &[add(1), jump_to_register(6), add(1)]);
    pair.set(&[(6, FIRST)]);
    for value in 1..5 {
        pair.put(SECOND, &[add(value)]);
        pair.set(&[(2, 0)]);
        let sum = pair.run_from(FIRST, STEPS);
        assert_eq!(sum, (2 + u32::from(value)) * ROUNDS);
    }
    drop(pair);
    assert_eq!(WARNINGS.load(Ordering::Relaxed), 1);
    let [blocks, restarts, starts] = COUNTS.each_ref().map(|count| count.load(Ordering::Relaxed));
    assert_eq!((blocks, restarts), (1, 0));
    assert!(starts >= 4 * u64::from(ROUNDS), "{starts}");
}

/// The state has a different program at the address of the machine code.
#[test]
fn a_loaded_state_does_not_use_old_code() {
    let program = |value| [add(value), jump(2, CODE), add(value)];
    let mut old = Pair::new(&program(1));
    old.set(&[(2, 0)]);
    assert_eq!(old.run(STEPS), 2 * STEPS as u32 / 3 + 1);
    let mut new = Pair::new(&program(10));
    new.set(&[(2, 0)]);
    let origin = Origin::new(b"the ROM", b"the image");
    let state = new.machines[1].save_state(&origin, 0).unwrap();
    old.machines = old
        .machines
        .map(|machine| machine.load_state(&origin, &state).unwrap().machine);
    assert!(old.machines[0].cpu.has_translator());
    assert_eq!(old.run(STEPS), 10 * (2 * STEPS as u32 / 3 + 1));
}

/// Each arena has 256 MiB of addresses. The other tests have some of them at the same time.
#[test]
#[cfg(target_os = "linux")]
fn the_end_of_a_runner_releases_its_memory() {
    const RUNNERS: u64 = 100;
    let size = || {
        let text = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = text
            .lines()
            .find(|line| line.starts_with("VmSize:"))
            .unwrap();
        let mut words = line.split_whitespace();
        words.nth(1).unwrap().parse::<u64>().unwrap() >> 10
    };
    let before = size();
    for _ in 0..RUNNERS {
        drop(Runner::new(0).unwrap());
    }
    let after = size();
    assert!(
        after < before + RUNNERS * 256 / 2,
        "{before} MiB, {after} MiB"
    );
}
