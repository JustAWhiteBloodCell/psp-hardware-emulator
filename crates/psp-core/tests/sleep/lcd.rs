//! The timing of the LCD in a new main chip. See docs/hardware/display.md#timing-after-a-reset

use super::board::Board;

const FIRST: u32 = 0x1E14_0010;
const TIMING: [u32; 8] = [41, 2, 2, 480, 2, 2, 10, 272];

fn timing(board: &mut Board) -> [u32; 8] {
    std::array::from_fn(|number| board.read(FIRST + 4 * number as u32))
}

fn write_other_timing(board: &mut Board) {
    for number in 0..8 {
        board.write(FIRST + 4 * number, 1);
    }
}

#[test]
fn it_is_there_after_the_power_on() {
    assert_eq!(timing(&mut Board::new()), TIMING);
}

#[test]
fn it_comes_back_after_a_sleep() {
    let mut board = Board::new();
    write_other_timing(&mut board);
    board.fall_asleep();
    board.press_power();
    assert_eq!(timing(&mut board), TIMING);
}

#[test]
fn it_comes_back_after_a_reset_by_syscon() {
    let mut board = Board::new();
    write_other_timing(&mut board);
    board.reset(1);
    assert_eq!(timing(&mut board), TIMING);
}
