use psp::input::{Input, KEYS, PAD};
use psp_core::buttons::{Button, Buttons};
use sdl3::{
    event::Event,
    gamepad::Button as PadButton,
    joystick::JoystickId,
    keyboard::{Mod, Scancode},
};

fn key(scancode: Scancode, is_down: bool) -> Event {
    let (timestamp, window_id, keycode, which, raw) = (0, 0, None, 0, 0);
    let (scancode, keymod, repeat) = (Some(scancode), Mod::empty(), false);
    if is_down {
        Event::KeyDown {
            timestamp,
            window_id,
            keycode,
            scancode,
            keymod,
            repeat,
            which,
            raw,
        }
    } else {
        Event::KeyUp {
            timestamp,
            window_id,
            keycode,
            scancode,
            keymod,
            repeat,
            which,
            raw,
        }
    }
}

fn pad(button: PadButton, is_down: bool) -> Event {
    let (timestamp, which) = (0, JoystickId::new(1));
    if is_down {
        Event::GamepadButtonDown {
            timestamp,
            which,
            button,
        }
    } else {
        Event::GamepadButtonUp {
            timestamp,
            which,
            button,
        }
    }
}

fn buttons(buttons: &[Button]) -> Buttons {
    buttons.iter().copied().collect()
}

#[test]
fn a_key_is_pressed_until_the_user_releases_it() {
    for (scancode, button) in KEYS {
        let mut input = Input::default();
        input.handle(&key(scancode, true));
        assert_eq!(input.take(), buttons(&[button]), "{scancode:?}");
        assert_eq!(input.take(), buttons(&[button]), "{scancode:?}");
        input.handle(&key(scancode, false));
        assert_eq!(input.take(), Buttons::default(), "{scancode:?}");
    }
}

#[test]
fn a_controller_has_the_same_buttons() {
    for (position, button) in PAD {
        let mut input = Input::default();
        input.handle(&pad(position, true));
        assert_eq!(input.take(), buttons(&[button]), "{position:?}");
        input.handle(&pad(position, false));
        assert_eq!(input.take(), Buttons::default(), "{position:?}");
    }
}

/// A frame can be long, because the emulator is slower than a console.
#[test]
fn a_short_press_stays_for_one_frame() {
    let mut input = Input::default();
    input.handle(&key(Scancode::X, true));
    input.handle(&key(Scancode::X, false));
    assert_eq!(input.take(), buttons(&[Button::Cross]));
    assert_eq!(input.take(), Buttons::default());
}

#[test]
fn a_key_and_the_controller_can_press_the_same_button() {
    let mut input = Input::default();
    input.handle(&key(Scancode::X, true));
    input.handle(&pad(PadButton::South, true));
    input.take();
    input.handle(&key(Scancode::X, false));
    assert_eq!(input.take(), buttons(&[Button::Cross]));
}

#[test]
fn an_unknown_key_does_nothing() {
    let mut input = Input::default();
    input.handle(&key(Scancode::F1, true));
    assert_eq!(input.take(), Buttons::default());
}

#[test]
fn a_removed_controller_releases_its_buttons() {
    let mut input = Input::default();
    input.handle(&key(Scancode::S, true));
    input.handle(&pad(PadButton::South, true));
    input.take();
    input.handle(&Event::GamepadRemoved {
        timestamp: 0,
        which: JoystickId::new(1),
    });
    assert_eq!(input.take(), buttons(&[Button::Triangle]));
}
