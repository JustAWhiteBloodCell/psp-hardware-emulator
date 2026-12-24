use super::*;

#[test]
fn a_texture_has_levels() {
    let commands = [(0xA1, 0x12_3450), (0xA9, 0x08_0100), (0xB9, 0x0709)];
    let level = TextureLevel {
        address: PhysAddr(0x0812_3450),
        stride: 256,
        width: 512,
        height: 128,
    };
    assert_eq!(state(&commands).state().texture_level(1), level);
}

#[test]
fn a_texture_has_a_mode() {
    let commands = [
        (0x1E, 1),
        (0xC2, 3 << 16 | 1 << 8 | 1),
        (0xC3, 5),
        (0xC6, 0x0104),
        (0xC7, 0x0100),
        (0xC8, 0xF0_0001),
        (0xC9, 0x01_0103),
        (0xCA, 0x12_3456),
        (0xD0, HALF),
    ];
    let texture = Texture {
        format: 5,
        is_swizzled: true,
        has_palette_for_each_level: true,
        last_level: 3,
        minify: 4,
        magnify: 1,
        is_clamped: (false, true),
        level_mode: 1,
        level_bias: -16,
        level_slope: 0.5,
        effect: 3,
        uses_alpha: true,
        doubles_color: true,
        environment_color: 0x12_3456,
    };
    assert_eq!(state(&commands).state().texture(), Some(texture));
    assert_eq!(state(&commands[1..]).state().texture(), None);
}

#[test]
fn texture_coordinates_and_palettes_have_their_own_state() {
    let engine = state(&[
        (0xC0, 0x0201),
        (0xC1, 0x0302),
        (0x48, ONE),
        (0x49, TWO),
        (0x4A, HALF),
        (0x4B, ONE),
        (0xB0, 0x40_0010),
        (0xB1, 0x08_0000),
        (0xC5, 2 << 16 | 0xFF << 8 | 3 << 2 | 3),
    ]);
    let mapping = TextureMapping {
        mode: 1,
        projection: 2,
        lights: (2, 3),
        scale: (1.0, 2.0),
        offset: (0.5, 1.0),
    };
    let palette = Palette {
        address: PhysAddr(0x0840_0010),
        format: PixelFormat::Rgba8888,
        shift: 3,
        mask: 0xFF,
        start: 32,
    };
    assert_eq!(engine.state().texture_mapping(), mapping);
    assert_eq!(engine.state().palette(), palette);
}
