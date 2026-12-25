use psp::stick_moves::StickMoves;
use psp_core::buttons::Stick;

const CENTER: Stick = Stick { x: 0x80, y: 0x80 };
const UP: Stick = Stick { x: 128, y: 0 };
const RIGHT: Stick = Stick { x: 255, y: 128 };

#[test]
fn the_stick_moves_from_the_first_to_the_last_frame() {
    let mut moves = StickMoves::default();
    moves.add(["128", "0", "3", "4"]).unwrap();
    let sticks = [2, 3, 4, 5].map(|frame| moves.choose(frame, CENTER));
    assert_eq!(sticks, [CENTER, UP, UP, CENTER]);
}

#[test]
fn the_last_option_is_before_the_others_and_before_the_window() {
    let mut moves = StickMoves::default();
    moves.add(["128", "0", "1", "3"]).unwrap();
    moves.add(["255", "128", "2", "2"]).unwrap();
    let window = Stick { x: 1, y: 2 };
    let sticks = [1, 2, 3, 4].map(|frame| moves.choose(frame, window));
    assert_eq!(sticks, [UP, RIGHT, UP, window]);
}

#[test]
fn an_error_names_the_value_that_is_not_correct() {
    let mut moves = StickMoves::default();
    let cases = [
        (["256", "0", "1", "2"], "X is 256"),
        (["0", "up", "1", "2"], "Y is up"),
        (["0", "0", "0", "2"], "FIRST is 0"),
        (["0", "0", "5", "4"], "LAST is 4"),
    ];
    for (values, expected) in cases {
        let error = moves.add(values).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}
