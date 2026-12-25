use psp::{
    controls::Controls,
    menu::{Item, Status},
};
use psp_core::buttons::{Button, Buttons};
use sdl3::{
    event::{Event, WindowEvent},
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
    assert_eq!(item(MouseButton::Left, 376.0, 0.0), Some(Item::End));
    assert_eq!(item(MouseButton::Left, 399.9, 11.9), Some(Item::End));
    for (x, y) in [(375.9, 5.0), (400.0, 5.0), (386.0, 12.0), (386.0, -0.1)] {
        assert_eq!(item(MouseButton::Left, x, y), None, "{x} {y}");
    }
    assert_eq!(item(MouseButton::Right, 386.0, 5.0), None);
}

/// A window with a different shape has black areas around the picture.
#[test]
fn a_click_outside_the_picture_does_nothing() {
    let mut controls = Controls::default();
    assert_eq!(controls.handle(&click(MouseButton::Left, -10.0, 5.0)), None);
}

fn running() -> Controls {
    let mut controls = Controls::default();
    controls.menu.show(Status {
        is_running: true,
        ..Status::default()
    });
    controls
}

fn power() -> Buttons {
    [Button::Power].into_iter().collect()
}

fn key_up(scancode: Scancode) -> Event {
    Event::KeyUp {
        timestamp: 0,
        window_id: 0,
        keycode: None,
        scancode: Some(scancode),
        keymod: Mod::empty(),
        repeat: false,
        which: 0,
        raw: 0,
    }
}

/// The place of the mouse does not change the release.
fn mouse_up(mouse_btn: MouseButton) -> Event {
    Event::MouseButtonUp {
        timestamp: 0,
        window_id: 0,
        which: 0,
        mouse_btn,
        clicks: 1,
        x: 0.0,
        y: 200.0,
    }
}

/// A short press and a long press have different functions.
#[test]
fn the_mouse_holds_the_power_switch_until_its_release() {
    let mut controls = running();
    assert_eq!(controls.handle(&click(MouseButton::Left, 230.0, 5.0)), None);
    controls.handle(&mouse_up(MouseButton::Right));
    for _ in 0..3 {
        assert_eq!(controls.input.take(), power());
    }
    controls.handle(&mouse_up(MouseButton::Left));
    assert_eq!(controls.input.take(), Buttons::default());
}

#[test]
fn the_return_key_holds_the_power_switch_until_its_release() {
    let mut controls = running();
    press(&mut controls, Scancode::F10);
    assert_eq!(press(&mut controls, Scancode::Return), None);
    assert!(!controls.menu.is_open());
    controls.handle(&down(Scancode::Return, true));
    for _ in 0..3 {
        assert_eq!(controls.input.take(), power());
    }
    controls.handle(&key_up(Scancode::Return));
    assert_eq!(controls.input.take(), Buttons::default());
}

/// SDL possibly sends no release of the mouse after this.
#[test]
fn the_power_switch_goes_up_when_the_window_loses_the_focus() {
    let mut controls = running();
    controls.handle(&click(MouseButton::Left, 230.0, 5.0));
    assert_eq!(controls.input.take(), power());
    controls.handle(&Event::Window {
        timestamp: 0,
        window_id: 0,
        win_event: WindowEvent::FocusLost,
    });
    assert_eq!(controls.input.take(), Buttons::default());
}

/// A frame can be longer than a click.
#[test]
fn a_short_click_holds_the_power_switch_for_one_frame() {
    let mut controls = running();
    controls.handle(&click(MouseButton::Left, 230.0, 5.0));
    controls.handle(&mouse_up(MouseButton::Left));
    assert_eq!(controls.input.take(), power());
    assert_eq!(controls.input.take(), Buttons::default());
}

#[test]
fn the_power_switch_does_nothing_after_the_run() {
    let mut controls = Controls::default();
    controls.handle(&click(MouseButton::Left, 230.0, 5.0));
    assert_eq!(controls.input.take(), Buttons::default());
}
