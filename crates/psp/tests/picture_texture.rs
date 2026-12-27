//! SDL permits only one window for each test program here, so this file has one test.

use psp::picture_texture::PictureTexture;
use psp_core::screen::{HEIGHT, WIDTH};
use std::error::Error;

#[test]
fn a_lost_texture_gets_one_new_texture() -> Result<(), Box<dyn Error>> {
    // This driver has no real window.
    assert!(sdl3::hint::set("SDL_VIDEO_DRIVER", "dummy"));
    let canvas = sdl3::init()?
        .video()?
        .window("test", WIDTH as u32, HEIGHT as u32)
        .build()?
        .into_canvas();
    let rgb = vec![0x40; WIDTH * HEIGHT * 3];
    let mut texture = PictureTexture::default();
    assert_eq!(texture.made(), 0);
    for made in 1..=2 {
        for _ in 0..3 {
            texture.update(&canvas, &rgb)?;
            assert_eq!(texture.made(), made);
        }
        texture.forget();
    }
    Ok(())
}
