//! Only a window of the SDL renderer can give its pixels, so a capture tells which one draws.

#[path = "../../gpu/tests/images/software_gpu.rs"]
mod software_gpu;

use psp::{graphics::Gpu, window::Window};
use psp_core::screen::{HEIGHT, WIDTH};

static PICTURE: [u8; WIDTH * HEIGHT * 3] = [0x80; WIDTH * HEIGHT * 3];

fn show_some_pictures(window: &mut Window) {
    for picture in [Some(&PICTURE[..]), None, Some(&PICTURE[..])] {
        assert!(window.show(picture).unwrap().is_continue());
    }
}

/// Regression: the program tried to show the last picture again, and gave the same error two times.
fn examine_an_error(window: &mut Window) {
    let too_short = &PICTURE[..3];
    assert!(window.show(Some(too_short)).is_err());
    assert!(window.show(Some(&PICTURE)).unwrap().is_break());
}

#[test]
fn the_gpu_draws_the_window() {
    software_gpu::run("the_gpu_draws_the_window", |_| {
        let gpu = Gpu::default();
        for _ in 0..2 {
            let mut window = Window::open_on(&gpu).unwrap();
            show_some_pictures(&mut window);
            assert!(window.capture(&PICTURE).is_err());
        }
        examine_an_error(&mut Window::open_on(&gpu).unwrap());
        assert_eq!(gpu.made(), 1);
    });
}

/// This driver of SDL has no GPU.
#[test]
fn the_sdl_renderer_draws_the_window_if_the_gpu_cannot() {
    assert!(sdl3::hint::set("SDL_VIDEO_DRIVER", "dummy"));
    let mut window = Window::open_on(&Gpu::default()).unwrap();
    show_some_pictures(&mut window);
    assert!(window.capture(&PICTURE).is_ok());
}
