//! The sleep and the power-off of the machine. See docs/design.md#sleep

mod board;
mod lcd;
mod off;
mod parts;
mod reset;
mod sections;
mod time;
mod umd_power;

use board::{Board, START};
use psp_core::syscon::Power;

#[test]
fn the_program_starts_again_at_the_wake_up() {
    let mut board = Board::new();
    board.run(START);
    assert_eq!(board.starts(), 1);
    board.fall_asleep();
    board.run(1000);
    assert_eq!(board.starts(), 1, "the CPU did a step during the sleep");
    board.press_power();
    board.run(START);
    assert_eq!(board.starts(), 2);
}

/// The boot ROM is not visible after a reset of the CPU, but it is again after a sleep.
#[test]
fn the_boot_rom_comes_back() {
    let mut board = Board::new();
    board.0.bus.memory.hide_boot_rom();
    board.fall_asleep();
    assert!(board.0.bus.memory.has_boot_rom());
}

/// The user still holds the switch that started the sleep.
#[test]
fn only_a_new_press_wakes_the_console() {
    let mut board = Board::new();
    board.press_power();
    board.fall_asleep();
    assert_eq!(board.0.power(), Power::Asleep);
    board.press_power();
    board.run(START);
    assert_eq!(board.starts(), 0, "the switch did not change");
    board.release();
    board.run(START);
    assert_eq!(board.starts(), 0, "a release is not a press");
    board.press_power();
    board.run(START);
    assert_eq!(board.starts(), 1);
}

#[test]
fn syscon_tells_the_reason_of_the_start() {
    let mut board = Board::new();
    assert_eq!(board.ask(0x0E, &[])[1], 0x8200);
    board.fall_asleep();
    board.press_power();
    board.release();
    assert_eq!(board.ask(0x0E, &[])[1], 0x8280, "a resume");
}

#[test]
fn there_is_no_picture_during_the_sleep() {
    let mut board = Board::new();
    for (offset, value) in [
        (0x00, 0x0400_0000),
        (0x04, 3),
        (0x08, 480),
        (0x0C, 512),
        (0x10, 3),
    ] {
        board.write(0x1C80_0100 + offset, value);
    }
    assert!(board.0.picture().unwrap().is_some());
    board.fall_asleep();
    assert_eq!(board.0.picture(), Ok(None));
}

/// If the firmware sees this press, it starts the next sleep at the release.
#[test]
fn the_firmware_does_not_see_the_press_that_ends_the_sleep() {
    const SWITCH: u32 = 0x1000;
    let mut board = Board::new();
    let switch = |board: &mut Board| board.ask(0x01, &[])[0] & SWITCH;
    board.fall_asleep();
    board.press_power();
    assert_eq!(switch(&mut board), 0);
    let bytes = board.save(0);
    let loaded = Board::new().0.load_state(&board::origin(), &bytes).unwrap();
    let mut loaded = Board(loaded.machine);
    for board in [&mut board, &mut loaded] {
        board.press_power();
        assert_eq!(switch(board), 0, "the user still holds it");
        board.release();
        assert_eq!(switch(board), 0);
        board.press_power();
        assert_eq!(switch(board), SWITCH, "a new press");
    }
}

/// A press while the console is on does not change the reason.
#[test]
fn a_press_without_a_sleep_is_not_a_resume() {
    let mut board = Board::new();
    board.press_power();
    board.release();
    assert_eq!(board.ask(0x0E, &[])[1], 0x8200);
}
