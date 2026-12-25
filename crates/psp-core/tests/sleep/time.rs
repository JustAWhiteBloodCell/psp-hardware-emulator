//! The steps and the clock during a sleep, and a save in it.

use super::board::{Board, START, origin};
use psp_core::{buttons::Buttons, machine::Machine};

const HALF_SECOND: u64 = 111_000_000;
const GET_CLOCK: u8 = 0x09;

/// Does steps and jumps, but no jump goes past the end.
fn run(board: &mut Board, steps: u64) {
    let mut step = 0;
    while step < steps {
        step += board.0.skip_idle(steps - step);
        if step < steps {
            board.0.step().unwrap();
            step += 1;
        }
    }
}

#[test]
fn the_clock_of_syscon_continues() {
    let mut board = Board::new();
    let clock = board.ask(GET_CLOCK, &[]);
    board.fall_asleep();
    run(&mut board, 3 * HALF_SECOND);
    board.press_power();
    board.release();
    let new = board.ask(GET_CLOCK, &[]);
    assert_eq!(clock[1..3], [0x8200, 0x0000]);
    assert_eq!(new[1..3], [0x8203, 0x0000]);
}

#[test]
fn a_jump_does_the_same_as_the_steps() {
    let [mut slow, mut fast] = [Board::new(), Board::new()];
    for board in [&mut slow, &mut fast] {
        board.run(START);
        board.fall_asleep();
    }
    slow.run(777);
    assert_eq!(fast.0.skip_idle(777), 777, "one jump");
    assert!(slow.save(0) == fast.save(0));
}

#[test]
fn a_state_from_after_the_wake_up_continues() {
    let mut expected = Board::new();
    expected.run(START);
    expected.fall_asleep();
    expected.press_power();
    expected.run(3);
    let bytes = expected.save(3);
    let loaded = Board::new().0.load_state(&origin(), &bytes).unwrap();
    let mut loaded = Board(loaded.machine);
    for board in [&mut expected, &mut loaded] {
        board.run(START);
        assert_eq!(board.starts(), 2);
        assert_eq!(board.ask(0x0E, &[])[1], 0x8280, "a resume");
    }
    assert!(expected.save(0) == loaded.save(0));
}

/// The program reads the step before it loads the state.
#[test]
fn a_state_with_earlier_warnings_gives_its_step() {
    let mut board = Board::new();
    board.read(0x1C10_0090);
    board.fall_asleep();
    assert_eq!(Machine::saved_step(&board.save(77)), Ok(77));
}

/// The program puts its own buttons into the machine after a load.
#[test]
fn a_state_from_the_sleep_continues() {
    let mut expected = Board::new();
    expected.run(START);
    expected.press_power();
    expected.fall_asleep();
    expected.release();
    expected.run(50);
    let bytes = expected.save(50);
    let loaded = Board::new().0.load_state(&origin(), &bytes).unwrap();
    let mut loaded = Board(loaded.machine);
    loaded.0.set_buttons(Buttons::default());
    for board in [&mut expected, &mut loaded] {
        board.run(50);
        assert_eq!(board.starts(), 1, "it still sleeps");
        board.press_power();
        board.run(START);
        assert_eq!(board.starts(), 2);
    }
    assert!(expected.save(0) == loaded.save(0));
}
