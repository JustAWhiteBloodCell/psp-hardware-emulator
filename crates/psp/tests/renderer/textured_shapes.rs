use crate::{
    bench::{Bench, OLD, RECTANGLES, SMOOTH, TRIANGLES, TexturedCorner, drawn},
    model::float,
    software_gpu,
};

const TEXTURE: u32 = 0x0800_8000;
const PALETTE: u32 = 0x0800_9000;
const TEXTURE_ON: u32 = 0x1E00_0001;
const SWIZZLED: u32 = 0xC200_0001;
const FILTER: u32 = 0xC600_0000;
const CLAMP_BOTH: u32 = 0xC700_0101;
const LEVEL: u32 = 0xC800_0000;
const EFFECT: u32 = 0xC900_0000;
const REPLACE: u32 = EFFECT | 3;
const WHITE: u32 = 0xFFFF_FFFF;

/// The color of a pixel from its coordinates.
type Picture = fn(u32, u32) -> u32;

/// The sides are powers of 2.
fn texture(format: u32, stride: u32, width: u32, height: u32) -> [u32; 5] {
    [
        TEXTURE_ON,
        0xA000_0000 | TEXTURE & 0xFF_FFFF,
        0xA808_0000 | stride,
        0xB800_0000 | height.ilog2() << 8 | width.ilog2(),
        0xC300_0000 | format,
    ]
}

fn texel(x: u32, y: u32) -> u32 {
    0xFF00_0000 | (y * 16 + 1) << 8 | (x * 16 + 1)
}

/// A texture with 4 x 4 texels.
fn bench_with_texels(device: &sdl3::gpu::Device) -> Bench {
    let mut bench = Bench::new(device);
    let texels: Vec<u32> = (0..16).map(|at| texel(at % 4, at / 4)).collect();
    bench.store(TEXTURE, &texels);
    bench
}

fn corner(u: u16, v: u16, x: i16, y: i16) -> TexturedCorner {
    (u, v, (x, y, WHITE))
}

/// Compares the square from (2, 3) with the size 4, and all pixels outside it.
fn assert_square(bench: &Bench, name: &str, expected: impl Fn(u32, u32) -> u32) {
    bench.assert_pixels(name, |x, y| {
        if (2..6).contains(&x) && (3..7).contains(&y) {
            drawn(expected(x - 2, y - 3))
        } else {
            OLD
        }
    });
}

#[test]
fn a_rectangle_shows_each_texel() {
    software_gpu::run("textured_shapes::a_rectangle_shows_each_texel", |device| {
        let mut bench = bench_with_texels(device);
        let commands = [&texture(3, 4, 4, 4)[..], &[REPLACE]].concat();
        let corners = [corner(0, 0, 2, 3), corner(4, 4, 6, 7)];
        bench
            .draw_textured(&commands, RECTANGLES, &corners)
            .unwrap();
        assert_square(&bench, "each texel", texel);
    });
}

/// The corners of a rectangle can mirror or turn the texture.
#[test]
fn the_corners_turn_the_texture() {
    software_gpu::run("textured_shapes::the_corners_turn_the_texture", |device| {
        let commands = [&texture(3, 4, 4, 4)[..], &[REPLACE]].concat();
        let cases: [(&str, [TexturedCorner; 2], Picture); 4] = [
            (
                "mirror",
                [corner(4, 0, 2, 3), corner(0, 4, 6, 7)],
                |x, y| texel(3 - x, y),
            ),
            (
                "from the end",
                [corner(0, 0, 6, 7), corner(4, 4, 2, 3)],
                |x, y| texel(3 - x, 3 - y),
            ),
            // V increases to the right, and U increases to the top.
            (
                "from the lower left",
                [corner(0, 0, 2, 7), corner(4, 4, 6, 3)],
                |x, y| texel(3 - y, x),
            ),
            (
                "from the upper right",
                [corner(0, 0, 6, 3), corner(4, 4, 2, 7)],
                |x, y| texel(y, 3 - x),
            ),
        ];
        for (name, corners, expected) in cases {
            let mut bench = bench_with_texels(device);
            bench
                .draw_textured(&commands, RECTANGLES, &corners)
                .unwrap();
            assert_square(&bench, name, expected);
        }
    });
}

#[test]
fn a_triangle_shows_the_texels() {
    software_gpu::run("textured_shapes::a_triangle_shows_the_texels", |device| {
        let mut bench = bench_with_texels(device);
        let commands = [&texture(3, 4, 4, 4)[..], &[REPLACE, SMOOTH]].concat();
        let corners = [corner(0, 0, 0, 0), corner(8, 0, 8, 0), corner(0, 8, 0, 8)];
        bench.draw_textured(&commands, TRIANGLES, &corners).unwrap();
        bench.assert_pixels("a triangle", |x, y| {
            if x + y < 7 {
                drawn(texel(x % 4, y % 4))
            } else {
                OLD
            }
        });
    });
}

#[test]
fn a_coordinate_outside_the_texture_repeats_or_stays_at_the_side() {
    software_gpu::run(
        "textured_shapes::a_coordinate_outside_the_texture_repeats_or_stays_at_the_side",
        |device| {
            let clamps: [(u32, Picture); 4] = [
                (0xC700_0000, |x, y| texel(x % 4, y % 4)),
                (0xC700_0001, |x, y| texel(x.min(3), y % 4)),
                (0xC700_0100, |x, y| texel(x % 4, y.min(3))),
                (CLAMP_BOTH, |x, y| texel(x.min(3), y.min(3))),
            ];
            for (clamp, expected) in clamps {
                let mut bench = bench_with_texels(device);
                let commands = [&texture(3, 4, 4, 4)[..], &[REPLACE, clamp]].concat();
                let corners = [corner(0, 0, 0, 0), corner(16, 16, 16, 16)];
                bench
                    .draw_textured(&commands, RECTANGLES, &corners)
                    .unwrap();
                bench.assert_pixels(&format!("{clamp:#x}"), |x, y| drawn(expected(x, y)));
            }
        },
    );
}

/// The numbers come from the formulas on the page. There is no tolerance, because the shader
/// calculates with integers.
#[test]
fn each_effect_mixes_the_texel_and_the_color() {
    software_gpu::run(
        "textured_shapes::each_effect_mixes_the_texel_and_the_color",
        |device| {
            const ALPHA: u32 = 0x100;
            const DOUBLE: u32 = 0x1_0000;
            let cases = [
                (0, [15, 62, 50]),
                (DOUBLE, [31, 125, 101]),
                (1, [40, 80, 255]),
                (1 | DOUBLE, [80, 160, 255]),
                (1 | ALPHA, [70, 140, 153]),
                (2, [86, 143, 30]),
                (3, [40, 80, 255]),
                (3 | DOUBLE, [80, 160, 255]),
                (4, [140, 255, 255]),
                (4 | DOUBLE, [255, 255, 255]),
                // The other numbers operate as add.
                (7, [140, 255, 255]),
            ];
            for (effect, [red, green, blue]) in cases {
                let mut bench = Bench::new(device);
                bench.store(TEXTURE, &[u32::from_le_bytes([40, 80, 255, 128])]);
                let environment = 0xCA00_0000 | 30 << 16 | 20 << 8 | 10;
                let commands = [&texture(3, 4, 1, 1)[..], &[EFFECT | effect, environment]].concat();
                let color = u32::from_le_bytes([100, 200, 50, 255]);
                let corners = [(0, 0, (0, 0, 0)), (1, 1, (1, 1, color))];
                bench
                    .draw_textured(&commands, RECTANGLES, &corners)
                    .unwrap();
                let expected = u32::from_le_bytes([red, green, blue, 0x40]);
                assert_eq!(bench.pixel(0, 0), expected, "the effect {effect:#x}");
            }
        },
    );
}

/// Draws a line with this number of pixels from 4 texels with the red values 0, 64, 128 and 192.
fn red_line(device: &sdl3::gpu::Device, commands: &[u32], width: u32) -> Vec<u8> {
    let mut bench = Bench::new(device);
    bench.store(TEXTURE, &[0, 64, 128, 192]);
    let commands = [&texture(3, 4, 4, 1)[..], &[REPLACE], commands].concat();
    let corners = [corner(0, 0, 0, 0), corner(4, 1, width as i16, 1)];
    bench
        .draw_textured(&commands, RECTANGLES, &corners)
        .unwrap();
    (0..width).map(|x| bench.pixel(x, 0) as u8).collect()
}

/// The GE uses 4 bits for the location between two texels.
#[test]
fn a_linear_filter_mixes_the_adjacent_texels() {
    software_gpu::run(
        "textured_shapes::a_linear_filter_mixes_the_adjacent_texels",
        |device| {
            let linear = FILTER | 0x101;
            let repeated = red_line(device, &[linear], 8);
            assert_eq!(repeated, [48, 16, 48, 80, 112, 144, 176, 144]);
            let clamped = red_line(device, &[linear, CLAMP_BOTH], 8);
            assert_eq!(clamped, [0, 16, 48, 80, 112, 144, 176, 192]);
        },
    );
}

/// The upper two texels give 0.5, and the lower two give 1.5. The GE drops these fractions before it
/// mixes the lines. One step for all four texels gives 1.
#[test]
fn the_linear_filter_drops_the_fraction_of_each_step() {
    software_gpu::run(
        "textured_shapes::the_linear_filter_drops_the_fraction_of_each_step",
        |device| {
            let mut bench = Bench::new(device);
            bench.store(TEXTURE, &[1, 0, 0, 0, 1, 2]);
            let commands = [&texture(3, 4, 2, 2)[..], &[REPLACE, FILTER | 0x101]].concat();
            let corners = [corner(0, 0, 0, 0), corner(2, 2, 1, 1)];
            bench
                .draw_textured(&commands, RECTANGLES, &corners)
                .unwrap();
            assert_eq!(bench.pixel(0, 0), drawn(0));
        },
    );
}

#[test]
fn the_size_on_the_screen_selects_the_filter() {
    software_gpu::run(
        "textured_shapes::the_size_on_the_screen_selects_the_filter",
        |device| {
            let (minify, magnify) = (FILTER | 1, FILTER | 0x100);
            let nearest = [0, 0, 64, 64, 128, 128, 192, 192];
            let linear = [48, 16, 48, 80, 112, 144, 176, 144];
            assert_eq!(red_line(device, &[minify], 8), nearest);
            assert_eq!(red_line(device, &[magnify], 8), linear);
            assert_eq!(red_line(device, &[minify], 2), [32, 160]);
            assert_eq!(red_line(device, &[magnify], 2), [64, 192]);
            // The same size uses the filter for a larger picture.
            assert_eq!(red_line(device, &[minify], 4), [0, 64, 128, 192]);
            // A constant level uses only the bias.
            let constant = LEVEL | 1;
            assert_eq!(red_line(device, &[magnify, constant], 2), [32, 160]);
            assert_eq!(red_line(device, &[minify, constant | 1 << 16], 8), linear);
            // Q is 1 in through mode, so a slope of 0.5 gives level 0.
            let (slope, half, one) = (LEVEL | 2, float(0xD0, 0.5), float(0xD0, 1.0));
            assert_eq!(red_line(device, &[minify, slope, half], 8), nearest);
            assert_eq!(red_line(device, &[minify, slope, one], 8), linear);
        },
    );
}

#[test]
fn a_list_can_use_a_palette_and_a_swizzled_texture() {
    software_gpu::run(
        "textured_shapes::a_list_can_use_a_palette_and_a_swizzled_texture",
        |device| {
            let mut bench = Bench::new(device);
            // Line 1 starts after 16 bytes. The colors have the format RGB565.
            bench.store(TEXTURE, &[0x0000_0100, 0, 0, 0, 0x0000_0002]);
            bench.store(PALETTE, &[0x07E0_001F, 0x0000_F800]);
            let palette = [0xB000_9000, 0xB108_0000, 0xC500_FF00, 0xC400_0001];
            let commands = [&texture(5, 32, 2, 2)[..], &[REPLACE, SWIZZLED], &palette].concat();
            let corners = [corner(0, 0, 0, 0), corner(2, 2, 2, 2)];
            bench
                .draw_textured(&commands, RECTANGLES, &corners)
                .unwrap();
            let pixels = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| bench.pixel(x, y));
            assert_eq!(pixels, [0xFF, 0xFF00, 0xFF_0000, 0xFF].map(drawn));
        },
    );
}

/// The first draw makes a blue square. The second one copies it 8 pixels to the right.
#[test]
fn a_texture_can_be_the_buffer_of_the_same_list() {
    software_gpu::run(
        "textured_shapes::a_texture_can_be_the_buffer_of_the_same_list",
        |device| {
            let mut bench = Bench::new(device);
            let blue = 0xFFFF_0000;
            let from_target = [
                TEXTURE_ON,
                0xA000_1000,
                0xA804_0010,
                0xB800_0404,
                0xC300_0003,
                REPLACE,
            ];
            let first = [0x0100_2000, RECTANGLES | 2];
            // The vertex address continues after the first two corners.
            let draw = [&first[..], &from_target, &[RECTANGLES | 2]].concat();
            let corners = [
                (0, 0, (0, 0, 0)),
                (4, 4, (4, 4, blue)),
                corner(0, 0, 8, 0),
                corner(4, 4, 12, 4),
            ];
            bench.store_textured(&corners);
            bench.run(&[&[0x1280_011E], &draw[..]].concat()).unwrap();
            bench.assert_pixels("two squares", |x, y| {
                if x % 8 < 4 && y < 4 { drawn(blue) } else { OLD }
            });
        },
    );
}

/// The alpha test shows the alpha that an effect calculates.
#[test]
fn each_effect_has_its_alpha() {
    software_gpu::run("textured_shapes::each_effect_has_its_alpha", |device| {
        const USES_ALPHA: u32 = 0x100;
        // The alpha of the vertices is 0x80, and the alpha of the texel is 0x90.
        for (effect, expected) in [
            (USES_ALPHA, 0x48),
            (USES_ALPHA | 1, 0x80),
            (USES_ALPHA | 2, 0x48),
            (USES_ALPHA | 3, 0x90),
            (USES_ALPHA | 4, 0x48),
            (0, 0x80),
            (3, 0x80),
        ] {
            for (reference, passes) in [(expected, true), (expected + 1, false)] {
                let mut bench = Bench::new(device);
                bench.store(TEXTURE, &[0x9000_0000; 16]);
                let test = [0x2200_0001, 0xDBFF_0002 | reference << 8];
                let commands = [&texture(3, 4, 4, 4)[..], &[EFFECT | effect], &test].concat();
                let corners = [(0, 0, (0, 0, 0)), (4, 4, (4, 4, 0x8000_0000))];
                bench
                    .draw_textured(&commands, RECTANGLES, &corners)
                    .unwrap();
                let is_drawn = bench.pixel(0, 0) != OLD;
                assert_eq!(is_drawn, passes, "effect {effect:#x} with {reference:#x}");
            }
        }
    });
}

/// The index 0 selects the first color of the palette. See
/// docs/hardware/graphics-engine.md#texture-without-memory
#[test]
fn a_texture_without_memory_has_texels_of_0() {
    software_gpu::run(
        "textured_shapes::a_texture_without_memory_has_texels_of_0",
        |device| {
            let cases = [("colors", 3, 0), ("indices", 5, 0x0012_3456)];
            for (name, format, expected) in cases {
                let mut bench = Bench::new(device);
                bench.store(PALETTE, &[0xFF12_3456, WHITE]);
                let palette = [0xB000_9000, 0xB108_0000, 0xC500_FF03, 0xC400_0001];
                let address = [0xA000_0000, 0xA800_0010];
                let texture = texture(format, 16, 4, 4);
                let commands = [&texture[..], &address, &[REPLACE], &palette].concat();
                let corners = [corner(0, 0, 2, 3), corner(4, 4, 6, 7)];
                bench
                    .draw_textured(&commands, RECTANGLES, &corners)
                    .unwrap();
                assert_square(&bench, name, |_, _| expected);
            }
        },
    );
}
