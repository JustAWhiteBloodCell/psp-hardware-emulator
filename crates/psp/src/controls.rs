//! Divides the events of the user between the PSP and the menu bar. See docs/menu-bar.md

use crate::{
    input::Input,
    menu::{Item, Key, Menu},
    menu_bar,
};
use sdl3::{event::Event, keyboard::Scancode, mouse::MouseButton};

const MENU_KEYS: [(Scancode, Key); 5] = [
    (Scancode::F10, Key::Menu),
    (Scancode::Left, Key::Left),
    (Scancode::Right, Key::Right),
    (Scancode::Return, Key::Start),
    (Scancode::Escape, Key::Close),
];

#[derive(Default)]
pub struct Controls {
    pub input: Input,
    pub menu: Menu,
}

impl Controls {
    /// Gives the item that the user starts. The mouse has the coordinates of the picture and the
    /// bar, and not the ones of the window.
    pub fn handle(&mut self, event: &Event) -> Option<Item> {
        if let Event::MouseButtonDown {
            mouse_btn: MouseButton::Left,
            x,
            y,
            ..
        } = event
        {
            return self.menu.click(menu_bar::column(*x, *y)?);
        }
        if let Event::KeyDown {
            scancode: Some(key),
            repeat,
            ..
        } = event
            && (self.menu.is_open() || *key == Scancode::F10)
        {
            // The PSP does not get this key.
            return if *repeat { None } else { self.press(*key) };
        }
        self.input.handle(event);
        None
    }

    fn press(&mut self, key: Scancode) -> Option<Item> {
        let key = find(key)?;
        self.input.release_keys();
        self.menu.press(key)
    }
}

fn find(wanted: Scancode) -> Option<Key> {
    MENU_KEYS
        .iter()
        .find_map(|&(scancode, key)| (scancode == wanted).then_some(key))
}
