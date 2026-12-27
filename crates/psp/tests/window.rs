//! SDL permits only one window for each test program here, so this file has one test.

use psp::{
    menu::{Item, Place, Status},
    window::Window,
};
use psp_core::{
    buttons::Button,
    screen::{HEIGHT, WIDTH},
};
use sdl3::{event::Event, mouse::MouseButton};
use std::error::Error;

/// The window shows each pixel two times as large.
fn click(window: &Window, x: f32) -> Result<(), Box<dyn Error>> {
    let event = Event::MouseButtonDown {
        timestamp: 0,
        window_id: window.id(),
        which: 0,
        mouse_btn: MouseButton::Left,
        clicks: 1,
        x,
        y: 10.0,
    };
    Ok(sdl3::init()?.event()?.push_event(event)?)
}

/// The window keeps its texture, and each picture replaces the one before.
fn examine_pictures(window: &mut Window) -> Result<(), Box<dyn Error>> {
    for level in [0x20, 0x80, 0xE0] {
        let rgb = vec![level; WIDTH * HEIGHT * 3];
        assert!(window.show(Some(&rgb))?.is_continue());
        let ppm = window.capture_picture(&rgb)?;
        assert!(ppm.ends_with(&vec![level; WIDTH * HEIGHT * 3]));
    }
    assert_eq!(window.new_textures(), 1);
    Ok(())
}

#[test]
fn a_click_in_the_window_starts_the_item_below_the_mouse() -> Result<(), Box<dyn Error>> {
    // This driver has no real window.
    assert!(sdl3::hint::set("SDL_VIDEO_DRIVER", "dummy"));
    let mut window = Window::open()?;
    let stick = Some(Place::Inside);
    examine_pictures(&mut window)?;
    window.show_status(Status {
        stick,
        disc: stick,
        is_running: true,
        has_state_file: true,
    });

    click(&window, 100.0)?;
    assert!(window.show(None)?.is_continue());
    assert_eq!(window.take_item(), Some(Item::Stick));
    assert_eq!(window.take_item(), None);

    click(&window, 250.0)?;
    assert!(window.show(None)?.is_continue());
    assert_eq!(window.take_item(), Some(Item::Disc));

    click(&window, 460.0)?;
    assert!(window.show(None)?.is_continue());
    assert_eq!(window.take_item(), None);
    let power = [Button::Power].into_iter().collect();
    assert_eq!(window.take_buttons(), power);

    for (x, item) in [(580.0, Item::Save), (680.0, Item::Load)] {
        click(&window, x)?;
        assert!(window.show(None)?.is_continue());
        assert_eq!(window.take_item(), Some(item));
    }

    click(&window, 780.0)?;
    assert!(window.show(None)?.is_break());
    Ok(())
}
