//! The input between the two threads of the program. See docs/design.md#threads-of-the-program

use psp::{
    input,
    long_wait::Progress,
    menu::Item,
    service::user::{Input, User},
};
use psp_core::buttons::{Button, Buttons};
use sdl3::{event::Event, gamepad::Button as PadButton, joystick::JoystickId};
use std::{sync::Arc, thread, time::Duration};

fn input(pressed: &[Button], held: &[Button]) -> Input {
    let buttons = |list: &[Button]| list.iter().copied().collect::<Buttons>();
    Input {
        pressed: buttons(pressed),
        held: buttons(held),
        ..Input::default()
    }
}

#[test]
fn a_short_press_in_a_slow_frame_is_not_lost() {
    let user = User::default();
    user.add_input(input(&[Button::Cross], &[]), Some(Item::Save));
    user.add_input(input(&[], &[]), None);
    let wishes = user.take_wishes().unwrap();
    assert_eq!(wishes.buttons, Buttons::default().with(Button::Cross));
    assert_eq!(wishes.item, Some(Item::Save));
    let wishes = user.take_wishes().unwrap();
    assert_eq!((wishes.buttons, wishes.item), (Buttons::default(), None));
}

/// The emulator can end two frames before the main thread reads the events again.
#[test]
fn a_button_that_is_down_stays_down_in_fast_frames() {
    let user = User::default();
    user.add_input(input(&[Button::Up], &[Button::Up]), None);
    for _ in 0..3 {
        let wishes = user.take_wishes().unwrap();
        assert_eq!(wishes.buttons, Buttons::default().with(Button::Up));
    }
    user.add_input(input(&[], &[]), None);
    assert_eq!(user.take_wishes().unwrap().buttons, Buttons::default());
}

fn pad(is_down: bool) -> Event {
    let (timestamp, which, button) = (0, JoystickId::new(1), PadButton::DPadUp);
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

/// The main thread reads the events more than one time in a slow frame.
#[test]
fn a_button_does_not_stay_down_after_its_release() {
    let user = User::default();
    let mut buttons = input::Input::default();
    let mut read = |events: &[Event]| {
        for event in events {
            buttons.handle(event);
        }
        user.add_input(Input::take(&mut buttons), None);
    };
    let up = Buttons::default().with(Button::Up);
    read(&[pad(true)]);
    assert_eq!(user.take_wishes().unwrap().buttons, up);
    read(&[]);
    read(&[pad(false)]);
    assert_eq!(user.take_wishes().unwrap().buttons, Buttons::default());

    // A short press still comes to the console.
    read(&[pad(true), pad(false)]);
    read(&[]);
    assert_eq!(user.take_wishes().unwrap().buttons, up);
    assert_eq!(user.take_wishes().unwrap().buttons, Buttons::default());
}

#[test]
fn the_end_and_an_error_stop_the_wait_for_a_frame() {
    let actions: [fn(&User); 3] = [User::add_shown_frame, User::end, |user| {
        user.stop("no GPU".into());
    }];
    for (number, action) in actions.into_iter().enumerate() {
        let user = Arc::new(User::default());
        let other = user.clone();
        let thread = thread::spawn(move || {
            other.wait_for(1, &Progress::default());
            other.take_wishes()
        });
        thread::sleep(Duration::from_millis(20));
        assert!(!thread.is_finished(), "{number}");
        action(&user);
        let wishes = thread.join().unwrap();
        assert_eq!(
            wishes.as_ref().err().map(String::as_str),
            (number == 2).then_some("no GPU")
        );
        let is_end = wishes.is_ok_and(|wishes| wishes.flow.is_break());
        assert_eq!(is_end, number == 1);
    }
}
