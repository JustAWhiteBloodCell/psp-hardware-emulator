use psp::{ppm, test_picture};
use psp_core::screen::{PixelFormat, WIDTH, to_rgb};

#[test]
fn a_ppm_file_has_a_header_and_then_the_pixels() {
    assert_eq!(
        ppm::encode(&[1, 2, 3, 4, 5, 6], 2, 1),
        b"P6\n2 1\n255\n\x01\x02\x03\x04\x05\x06"
    );
}

#[test]
fn the_test_picture_starts_white_and_ends_black() {
    let bars = test_picture::color_bars();
    let rgb = to_rgb(&bars, test_picture::STRIDE, PixelFormat::Rgba8888).unwrap();
    let pixel = |x: usize| &rgb[x * 3..][..3];
    assert_eq!(pixel(0), [255, 255, 255]);
    assert_eq!(pixel(WIDTH / 8), [255, 255, 0]);
    assert_eq!(pixel(WIDTH - 1), [0, 0, 0]);
}
