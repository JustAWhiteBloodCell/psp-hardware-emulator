//! The power-off, after which only syscon keeps data. See docs/design.md#power-off

use super::{
    board::{Board, START, origin},
    parts::{NAND_WRITE_STEPS, change_each_part, write_nand_page},
    sections::sections,
};
use psp_core::{buttons::Buttons, syscon::Power};

/// A new machine that gets the files of the last run.
fn next_run(board: &mut Board) -> Board {
    let mut next = Board::new();
    next.0.nand.apply(&board.0.nand.changes());
    next.0.set_syscon_state(&board.0.syscon_state());
    next
}

#[test]
fn a_new_press_is_a_cold_start() {
    let mut board = Board::new();
    board.run(START);
    assert_eq!(board.0.power(), Power::On);
    board.press_power();
    board.switch_off();
    for step in ["the user holds the switch", "the user releases it"] {
        board.run(START);
        assert_eq!(board.0.power(), Power::Off, "{step}");
        assert_eq!(board.0.picture(), Ok(None));
        board.release();
    }
    board.press_power();
    assert_eq!(board.0.power(), Power::On);
    board.run(START);
    assert_eq!(board.starts(), 1, "the main RAM kept the first start");
}

#[test]
fn the_console_is_then_as_in_the_next_run() {
    let mut board = Board::new();
    change_each_part(&mut board);
    board.write(0x0800_1000, 0x1234_5678);
    board.ask(0x23, &[0x0E, 1, 2, 3, 4]);
    board.ask(0x25, &[1, 2, 3, 4, 5, 6, 7, 8]);
    board.ask(0x20, &[1, 2, 3, 4]);
    board.ask(0x22, &[5, 6, 7, 8]);
    write_nand_page(&mut board, 64);
    board.run(NAND_WRITE_STEPS);
    board.switch_off();
    board.press_power();
    board.release();
    let mut next = next_run(&mut board);
    assert_eq!(board.0.nand.changes().len(), 1);
    for steps in [START, 0] {
        let [now, expected] = [&mut board, &mut next].map(|board| sections(&board.save(0)));
        assert!(now.keys().eq(expected.keys()));
        for (name, data) in &now {
            // This section has the warnings of the run.
            assert!(name == "run" || *data == expected[name], "{name}");
        }
        board.run(steps);
        next.run(steps);
    }
}

/// A resume is a different start.
#[test]
fn the_start_after_a_sleep_and_a_power_off_is_cold() {
    let mut board = Board::new();
    board.fall_asleep();
    board.press_power();
    board.release();
    board.switch_off();
    board.press_power();
    assert_eq!(board.ask(0x0E, &[])[1], 0x8200);
    assert_eq!(
        board.ask(0x01, &[])[0] & 0x1000,
        0,
        "the user still holds it"
    );
}

#[test]
fn a_state_from_the_power_off_continues() {
    let mut expected = Board::new();
    expected.run(START);
    expected.press_power();
    expected.switch_off();
    expected.release();
    expected.run(50);
    let bytes = expected.save(50);
    let loaded = Board::new().0.load_state(&origin(), &bytes).unwrap();
    let mut loaded = Board(loaded.machine);
    loaded.0.set_buttons(Buttons::default());
    for board in [&mut expected, &mut loaded] {
        assert_eq!(board.0.skip_idle(1000), 1000, "the clock continues");
        assert_eq!(board.0.power(), Power::Off);
        board.press_power();
        board.run(START);
        assert_eq!(board.starts(), 1);
    }
    assert!(expected.save(0) == loaded.save(0));
}
