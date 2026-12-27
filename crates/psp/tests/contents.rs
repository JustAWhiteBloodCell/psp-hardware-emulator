//! The images for the window have the same pixels as the window of the SDL renderer.

#[path = "../../gpu/tests/images/software_gpu.rs"]
mod software_gpu;

use gpu::{Image, Kind};
use psp::{contents::Contents, layout, menu::Menu, menu_bar, window::Window};
use psp_core::screen::{HEIGHT, WIDTH};
use sdl3::gpu::Device;

/// Each pixel is different from its neighbors.
fn picture() -> Vec<u8> {
    let pixels = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| [x, y, x / 256 * 16 + y / 256]));
    pixels.flatten().map(|value| value as u8).collect()
}

/// Draws the contents into a texture with this size, and gives the RGB pixels.
fn draw(device: &Device, contents: &Contents, (width, height): (u32, u32)) -> Vec<u8> {
    let image = Image::new(device, Kind::Color, width, height).unwrap();
    image
        .upload(&vec![0x55; (width * height * 4) as usize])
        .unwrap();
    let command = device.acquire_command_buffer().unwrap();
    contents.draw(&command, image.texture()).unwrap();
    command.submit().unwrap();
    let rgba = image.download().unwrap();
    let pixels = rgba.as_chunks::<4>().0.iter();
    pixels.flat_map(|&[r, g, b, _]| [r, g, b]).collect()
}

/// The window of the SDL renderer shows each pixel two times as large.
fn captured() -> Vec<u8> {
    let ppm = Window::open().unwrap().capture(&picture()).unwrap();
    let size = WIDTH * layout::HEIGHT * 4 * 3;
    ppm[ppm.len() - size..].to_vec()
}

#[test]
fn the_window_has_the_pixels_of_the_sdl_renderer() {
    let name = "the_window_has_the_pixels_of_the_sdl_renderer";
    software_gpu::run(name, |device| {
        let mut contents = Contents::new(device).unwrap();
        contents.update(Some(&picture()), &Menu::default()).unwrap();
        let expected = captured();
        let size = (WIDTH as u32, layout::HEIGHT as u32);
        let twice = draw(device, &contents, (size.0 * 2, size.1 * 2));
        assert!(twice == expected, "the window with its usual size");

        // Each second pixel of each second line.
        let lines = expected.chunks(WIDTH * 2 * 3).step_by(2);
        let small: Vec<u8> = lines
            .flat_map(|line| line.chunks(3).step_by(2).flatten().copied())
            .collect();
        let once = draw(device, &contents, size);
        assert!(once == small, "a window with scale 1");
        assert!(once[menu_bar::HEIGHT * WIDTH * 3..] == picture());
    });
}

#[test]
fn a_window_without_a_picture_is_black_below_the_bar() {
    let name = "a_window_without_a_picture_is_black_below_the_bar";
    software_gpu::run(name, |device| {
        let mut contents = Contents::new(device).unwrap();
        let menu = Menu::default();
        contents.update(Some(&picture()), &menu).unwrap();
        contents.update(None, &menu).unwrap();
        let pixels = draw(device, &contents, (480, 300));
        let is_black = |line: usize| pixels[line * WIDTH * 3..][..WIDTH * 3] == [0; WIDTH * 3];
        assert!((0..8).all(is_black), "above the bar");
        assert!(!is_black(8), "the bar");
        assert!((20..300).all(is_black), "below the bar");
    });
}

#[test]
fn the_bar_shows_a_new_message() {
    software_gpu::run("the_bar_shows_a_new_message", |device| {
        let mut contents = Contents::new(device).unwrap();
        let mut menu = Menu::default();
        contents.update(None, &menu).unwrap();
        let before = draw(device, &contents, (480, 284));
        menu.show_message("a message");
        contents.update(None, &menu).unwrap();
        assert!(draw(device, &contents, (480, 284)) != before);
    });
}

#[test]
fn a_very_small_window_is_not_an_error() {
    software_gpu::run("a_very_small_window_is_not_an_error", |device| {
        let mut contents = Contents::new(device).unwrap();
        contents.update(Some(&picture()), &Menu::default()).unwrap();
        for size in [(1, 1), (2, 300), (300, 2), (30, 17)] {
            draw(device, &contents, size);
        }
    });
}
