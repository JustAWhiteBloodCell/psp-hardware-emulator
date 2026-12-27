use psp::{
    menu::{Key, Menu},
    menu_bar,
};
use psp_core::screen::WIDTH;
use sdl3::{pixels::PixelFormat, surface::Surface};
use std::error::Error;

const BACKGROUND: [u8; 3] = [40; 3];
const LIGHT: [u8; 3] = [235; 3];

/// The bytes of one line in the bar.
fn line(menu: &Menu, y: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let surface = Surface::new(WIDTH as u32, menu_bar::HEIGHT as u32, PixelFormat::RGB24)?;
    let mut canvas = surface.into_canvas()?;
    menu_bar::draw(&mut canvas, menu)?;
    canvas.present();
    let surface = canvas.into_surface();
    let start = y * surface.pitch() as usize;
    Ok(surface.with_lock(|bytes| bytes[start..][..WIDTH * 3].to_vec()))
}

/// The top line has no part of a character.
#[test]
fn a_surface_without_a_window_gets_the_bar() -> Result<(), Box<dyn Error>> {
    let mut menu = Menu::default();
    let is_light = |line: &[u8]| line.as_chunks().0.contains(&LIGHT);
    assert_eq!(line(&menu, 0)?, BACKGROUND.repeat(WIDTH));
    assert!(is_light(&line(&menu, 5)?), "there is no text");
    menu.press(Key::Menu);
    assert!(is_light(&line(&menu, 0)?), "there is no selection");
    Ok(())
}
