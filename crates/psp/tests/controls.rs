use psp::{controls::Controls, menu::Item};
use psp_core::buttons::{Button, Buttons};
use sdl3::{
    event::Event,
    keyboard::{Mod, Scancode},
    mouse::MouseButton,
};

fn down(scancode: Scancode, repeat: bool) -> Event {
    Event::KeyDown {
        timestamp: 0,
        window_id: 0,
        keycode: None,
        scancode: Some(scancode),
        keymod: Mod::empty(),
        repeat,
        which: 0,
        raw: 0,
    }
}

fn press(controls: &mut Controls, scancode: Scancode) -> Option<Item> {
    controls.handle(&down(scancode, false))
}

fn click(mouse_btn: MouseButton, x: f32, y: f32) -> Event {
    Event::MouseButtonDown {
        timestamp: 0,
        window_id: 0,
        which: 0,
        mouse_btn,
        clicks: 1,
        x,
        y,
    }
}

#[test]
fn the_psp_does_not_get_the_keys_of_the_open_menu() {
    let mut controls = Controls::default();
    press(&mut controls, Scancode::F10);
    for key in [Scancode::Left, Scancode::Right, Scancode::X] {
        assert_eq!(press(&mut controls, key), None);
    }
    assert_eq!(controls.input.take(), Buttons::default());
    assert_eq!(press(&mut controls, Scancode::Return), Some(Item::End));
    assert_eq!(controls.input.take(), Buttons::default());
}

#[test]
fn the_menu_releases_the_keys_that_are_down() {
    let mut controls = Controls::default();
    press(&mut controls, Scancode::X);
    press(&mut controls, Scancode::F10);
    assert_eq!(controls.input.take(), Buttons::default());
}

/// SDL sends the key again and again while it is down.
#[test]
fn a_key_that_stays_down_after_the_menu_is_not_a_press() {
    for (key, is_open) in [(Scancode::Return, true), (Scancode::Right, false)] {
        let mut controls = Controls::default();
        press(&mut controls, Scancode::F10);
        press(&mut controls, key);
        if !is_open {
            press(&mut controls, Scancode::Escape);
        }
        controls.handle(&down(key, true));
        assert_eq!(controls.input.take(), Buttons::default(), "{key:?}");
        press(&mut controls, Scancode::X);
        assert_eq!(controls.input.take(), [Button::Cross].into_iter().collect());
    }
}

#[test]
fn a_key_that_stays_down_does_not_open_and_close_the_menu() {
    let mut controls = Controls::default();
    press(&mut controls, Scancode::F10);
    controls.handle(&down(Scancode::F10, true));
    assert!(controls.menu.is_open());
}

#[test]
fn a_click_on_the_bar_starts_an_item() {
    let mut controls = Controls::default();
    let mut item = |button, x, y| controls.handle(&click(button, x, y));
    assert_eq!(item(MouseButton::Left, 120.0, 0.0), Some(Item::End));
    assert_eq!(item(MouseButton::Left, 143.9, 11.9), Some(Item::End));
    for (x, y) in [(119.9, 5.0), (144.0, 5.0), (130.0, 12.0), (130.0, -0.1)] {
        assert_eq!(item(MouseButton::Left, x, y), None, "{x} {y}");
    }
    assert_eq!(item(MouseButton::Right, 130.0, 5.0), None);
}

/// A window with a different shape has black areas around the picture.
#[test]
fn a_click_outside_the_picture_does_nothing() {
    let mut controls = Controls::default();
    assert_eq!(controls.handle(&click(MouseButton::Left, -10.0, 5.0)), None);
}
