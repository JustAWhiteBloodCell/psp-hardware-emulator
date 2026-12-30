//! The JIT after a sleep, a power-off and a reset by syscon. The machine is then new, and only a
//! power-off removes the main RAM. See docs/jit.md

use crate::{
    board::{Board, PIN_SET, REQUEST, START},
    encode::{immediate, jump},
    pair::{CODE, Pair},
};
use jit::Runner;
use std::sync::atomic::{AtomicU64, Ordering};

const ROUNDS: u32 = 50;
const STEPS: u64 = 3 * ROUNDS as u64;
const RESET: u8 = 0x32;

/// A loop that adds this value two times in each round.
fn program(value: u16) -> [u32; 3] {
    let add = immediate(0x09, 2, 2, value);
    [add, jump(2, CODE), add]
}

/// Two test boards that wait in their boot ROM.
fn boards(runner: Runner) -> Pair {
    let mut pair = Pair {
        machines: [Board::new().0, Board::new().0],
    };
    pair.machines[0].cpu.set_translator(Box::new(runner));
    pair.each(|machine| machine.check_events(false));
    on_boards(pair, |board| board.run(START))
}

fn on_boards(pair: Pair, change: impl Fn(&mut Board)) -> Pair {
    let machines = pair.machines.map(|machine| {
        let mut board = Board(machine);
        change(&mut board);
        board.0
    });
    Pair { machines }
}

fn sleep(board: &mut Board) {
    board.fall_asleep();
    start_again(board);
}

fn switch_off(board: &mut Board) {
    board.switch_off();
    start_again(board);
}

/// The boot ROM runs again after the new press.
fn start_again(board: &mut Board) {
    board.run(START);
    board.press_power();
    board.run(START);
    board.release();
    board.run(START);
}

/// The main CPU starts immediately.
fn reset(board: &mut Board) {
    board.reset(1);
    board.run(START);
}

fn compare_run(pair: &mut Pair, value: u32) {
    pair.set(&[(2, 0)]);
    assert_eq!(pair.run_from(CODE, STEPS), 2 * value * ROUNDS);
    pair.compare_saved_states();
}

#[test]
fn the_program_in_the_main_ram_has_blocks_again_after_a_new_start() {
    static INSTRUCTIONS: AtomicU64 = AtomicU64::new(0);
    for stop in [sleep, reset] {
        let runner = Runner::new(0).unwrap();
        let runner =
            runner.with_report(|counts| INSTRUCTIONS.store(counts.instructions, Ordering::Relaxed));
        let mut pair = boards(runner);
        pair.put(CODE, &program(1));
        compare_run(&mut pair, 1);
        let mut pair = on_boards(pair, stop);
        assert!(pair.machines[0].cpu.has_translator());
        compare_run(&mut pair, 1);
        drop(pair);
        // The run before the new start has not more than `STEPS` of them.
        assert!(INSTRUCTIONS.swap(0, Ordering::Relaxed) > STEPS);
    }
}

/// The new program is at the address of the old blocks.
#[test]
fn no_old_block_runs_after_a_new_start() {
    for stop in [sleep, switch_off, reset] {
        let mut pair = boards(Runner::new(0).unwrap());
        pair.put(CODE, &program(1));
        compare_run(&mut pair, 1);
        let mut pair = on_boards(pair, stop);
        assert!(pair.machines[0].cpu.has_translator());
        pair.put(CODE, &program(10));
        compare_run(&mut pair, 10);
    }
}

/// The store that starts the reset is in a block, so the block must end there.
#[test]
fn a_block_can_reset_the_main_chip() {
    const STORE_WORD: u32 = 0x2B;
    const PIN: usize = 3;
    const VALUE: usize = 4;
    let add = immediate(0x09, 2, 2, 1);
    let store = immediate(STORE_WORD, VALUE as u32, PIN as u32, 0);
    let mut pair = boards(Runner::new(0).unwrap());
    pair.put(CODE, &[add, store, add, jump(2, CODE), add]);
    // The store changes no pin, so this run only makes the block.
    pair.set(&[(PIN, 0xA000_0000 | PIN_SET), (VALUE, 0)]);
    pair.run_from(CODE, STEPS);
    let mut pair = on_boards(pair, |board| board.prepare_request(RESET, &[1]));
    pair.set(&[(VALUE, REQUEST)]);
    pair.run_from(CODE, STEPS);
    pair.compare_saved_states();
    for machine in pair.machines {
        assert_eq!(Board(machine).starts(), 2);
    }
}
