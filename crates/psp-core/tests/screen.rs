use psp_core::screen::{HEIGHT, PixelFormat, WIDTH, to_rgb};

const STRIDE: usize = 512;

fn first_pixel(format: PixelFormat, pixel: &[u8]) -> Vec<u8> {
    let framebuffer = pixel.repeat(STRIDE * HEIGHT);
    to_rgb(&framebuffer, STRIDE, format).unwrap()[..3].to_vec()
}

#[test]
fn each_format_gives_the_full_color_range() {
    use PixelFormat::*;
    for (format, pixel, rgb) in [
        (Rgb565, 0x001F_u16, [255, 0, 0]),
        (Rgb565, 0x07E0, [0, 255, 0]),
        (Rgb565, 0xF800, [0, 0, 255]),
        (Rgba5551, 0x001F, [255, 0, 0]),
        (Rgba5551, 0x03E0, [0, 255, 0]),
        (Rgba5551, 0x7C00, [0, 0, 255]),
        (Rgba4444, 0x000F, [255, 0, 0]),
        (Rgba4444, 0x00F0, [0, 255, 0]),
        (Rgba4444, 0x0F00, [0, 0, 255]),
    ] {
        assert_eq!(
            first_pixel(format, &pixel.to_le_bytes()),
            rgb,
            "{format:?} {pixel:#x}"
        );
    }
    assert_eq!(first_pixel(Rgba8888, &[1, 2, 3, 4]), [1, 2, 3]);
}

#[test]
fn the_stride_is_not_part_of_the_picture() {
    let mut framebuffer = vec![0; STRIDE * HEIGHT * 4];
    framebuffer[STRIDE * 4] = 200;
    let rgb = to_rgb(&framebuffer, STRIDE, PixelFormat::Rgba8888).unwrap();
    assert_eq!(rgb.len(), WIDTH * HEIGHT * 3);
    assert_eq!(rgb[WIDTH * 3], 200);
}

#[test]
fn a_small_framebuffer_gives_no_picture() {
    assert_eq!(to_rgb(&[0; 100], STRIDE, PixelFormat::Rgba8888), None);
}

#[test]
fn an_encoded_pixel_keeps_all_bits() {
    use PixelFormat::*;
    for format in [Rgb565, Rgba5551, Rgba4444] {
        for value in 0..=u16::MAX {
            let pixel = value.to_le_bytes();
            let encoded = format.encode(format.rgba(&pixel));
            assert_eq!(encoded[..2], pixel, "{format:?} {value:#x}");
        }
    }
    assert_eq!(Rgba8888.encode([1, 2, 3, 4]), [1, 2, 3, 4]);
}

/// The GPU of the host has 8 bits for each color. The low bits get lost.
#[test]
fn a_format_with_fewer_bits_keeps_the_high_bits() {
    use PixelFormat::*;
    let color = [0x87, 0x83, 0x8F, 0x7F];
    for (format, expected) in [(Rgb565, 0x8C10_u16), (Rgba5551, 0x4610), (Rgba4444, 0x7888)] {
        let encoded = format.encode(color);
        assert_eq!(encoded[..2], expected.to_le_bytes(), "{format:?}");
    }
}
