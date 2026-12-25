//! Divides the events of the user between the PSP and the menu bar. See docs/menu-bar.md

use crate::{
    input::{Input, Source},
    menu::{Item, Key, Menu},
    menu_bar,
};
use psp_core::buttons::Button;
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
    /// Gives the item that the user starts, but not "Power", which is a button. The mouse has the
    /// coordinates of the picture and the bar, and not the ones of the window.
    pub fn handle(&mut self, event: &Event) -> Option<Item> {
        if let Event::MouseButtonDown {
            mouse_btn: MouseButton::Left,
            x,
            y,
            ..
        } = event
        {
            let item = self.menu.click(menu_bar::column(*x, *y)?)?;
            return self.start(item, Source::Mouse);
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
        let menu_key = find(key)?;
        self.input.release_keys();
        let item = self.menu.press(menu_key)?;
        self.start(item, Source::Key(key))
    }

    /// The power switch stays down until the user releases the source. All other items operate
    /// one time.
    fn start(&mut self, item: Item, source: Source) -> Option<Item> {
        if item == Item::Power {
            self.input.hold(source, Button::Power);
            return None;
        }
        Some(item)
    }
}

fn find(wanted: Scancode) -> Option<Key> {
    MENU_KEYS
        .iter()
        .find_map(|&(scancode, key)| (scancode == wanted).then_some(key))
}
