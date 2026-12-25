use psp::presses::Presses;
use psp_core::buttons::{Button, Buttons};

fn buttons<const N: usize>(pressed: [Button; N]) -> Buttons {
    pressed.into_iter().collect()
}

#[test]
fn a_button_is_pressed_from_the_first_to_the_last_frame() {
    let mut presses = Presses::default();
    presses.add("circle", "3", "4").unwrap();
    let frames = [2, 3, 4, 5].map(|frame| presses.join(frame, Buttons::default()));
    let circle = buttons([Button::Circle]);
    assert_eq!(frames, [buttons([]), circle, circle, buttons([])]);
}

#[test]
fn different_presses_and_the_window_can_use_the_same_frame() {
    let mut presses = Presses::default();
    presses.add("up", "1", "1").unwrap();
    presses.add("volume-down", "1", "9").unwrap();
    let all = buttons([Button::Up, Button::VolumeDown, Button::Start]);
    assert_eq!(presses.join(1, buttons([Button::Start])), all);
}

#[test]
fn the_power_switch_is_a_button() {
    let mut presses = Presses::default();
    presses.add("power", "1", "1").unwrap();
    let pressed = presses.join(1, Buttons::default());
    assert_eq!(pressed, buttons([Button::Power]));
}

#[test]
fn an_error_names_the_value_that_is_not_correct() {
    let mut presses = Presses::default();
    let cases = [
        (["circel", "1", "2"], "circel"),
        (["circle", "one", "2"], "FIRST is one"),
        (["circle", "0", "2"], "FIRST is 0"),
        (["circle", "1", "-2"], "LAST is -2"),
        (["circle", "5", "4"], "LAST is 4"),
    ];
    for ([button, first, last], expected) in cases {
        let error = presses.add(button, first, last).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
}
