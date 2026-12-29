//! The rules are in docs/hardware/graphics-engine.md#texture-levels.

use crate::{
    bench::{Bench, OLD, RECTANGLES, SIDE, TARGET, TRIANGLES, drawn},
    geometry::{Vertex, level_q, transform, triangle},
    model::{PROJECTION, Random, draw, float, identity, matrix},
    smooth_colors::center,
    software_gpu,
    texture_coordinates::corner,
};
use sdl3::gpu::Device;

const TEXTURE: u32 = 0x0800_8000;
const PALETTE: u32 = 0x0800_9000;
/// The bytes between the levels.
const LEVEL_STEP: u32 = 0x400;
const REPLACE: u32 = 0xC900_0003;
const LEVEL_MODE: u32 = 0xC800_0000;
const CONSTANT: u32 = 1;
const SLOPE: u32 = 2;
const FILTER: u32 = 0xC600_0000;
/// A smaller picture uses the smaller levels.
const USES_LEVELS: u32 = 4;
const MIXES_LEVELS: u32 = 2;
const LINEAR: u32 = 0x101;
const REDS: [i32; 4] = [16, 80, 144, 208];

/// Four levels. The first one has 8 x 8 texels, and the last one has 1.
fn levels(format: u32) -> Vec<u32> {
    let level = |level: u32| {
        let size = 3 - level;
        [
            (0xA0 + level) << 24 | (TEXTURE + level * LEVEL_STEP) & 0xFF_FFFF,
            (0xA8 + level) << 24 | 0x8_0010, // the stride is 16
            (0xB8 + level) << 24 | size << 8 | size,
        ]
    };
    let mut commands: Vec<u32> = (0..4).flat_map(level).collect();
    commands.extend([
        0x1E00_0001,
        0xC203_0000,
        0xC300_0000 | format,
        FILTER | USES_LEVELS,
        LEVEL_MODE,
        REPLACE,
    ]);
    commands
}

/// Each level has one color.
fn bench_with_levels(device: &Device) -> Bench {
    let mut bench = Bench::new(device);
    for (level, red) in (0..).zip(REDS) {
        bench.store(TEXTURE + level * LEVEL_STEP, &[red as u32; 128]);
    }
    bench
}

/// The logarithm in 1/16. It is linear between two powers of 2.
fn logarithm(number: f32) -> i32 {
    (number.to_bits() >> 19) as i32 - 127 * 16
}

/// The red of a pixel. The level is in 1/16.
fn red(level: i32, mixes: bool) -> u32 {
    let level = level.clamp(0, 48);
    let red = if mixes {
        let (first, part) = (level as usize / 16, level % 16);
        let second = REDS[(first + 1).min(3)];
        (REDS[first] * (16 - part) + second * part) / 16
    } else if level == 0 {
        REDS[0]
    } else {
        REDS[(level as usize + 8) / 16]
    };
    red as u32
}

fn assert_red(bench: &Bench, name: &str, expected: impl Fn(u32) -> u32) {
    bench.assert_pixels(name, |x, y| match y {
        0..8 if x < 8 => drawn(expected(x)),
        _ => OLD,
    });
}

/// Draws 8 x 8 pixels that go to these texture coordinates.
fn draw_square(bench: &mut Bench, commands: &[u32], (u, v): (u16, u16)) {
    let white = 0xFF_FFFF;
    let corners = [(0, 0, (0, 0, white)), (u, v, (8, 8, white))];
    let commands = [&levels(3), commands].concat();
    bench
        .draw_textured(&commands, RECTANGLES, &corners)
        .unwrap();
}

#[test]
fn the_size_on_the_screen_selects_the_level() {
    software_gpu::run(
        "texture_levels::the_size_on_the_screen_selects_the_level",
        |device| {
            for (u, v, level) in [
                (4, 4, 0),
                (8, 8, 0),
                (16, 8, 1),
                (8, 16, 1),
                (32, 16, 2),
                (64, 0, 3),
                // There is no smaller level.
                (128, 0, 3),
            ] {
                let mut bench = bench_with_levels(device);
                draw_square(&mut bench, &[], (u, v));
                assert_red(&bench, &format!("{u} x {v}"), |_| red(level * 16, false));
            }
        },
    );
}

/// The rectangle goes up, so U changes with Y.
#[test]
fn a_turned_texture_selects_the_same_level() {
    software_gpu::run(
        "texture_levels::a_turned_texture_selects_the_same_level",
        |device| {
            let mut bench = bench_with_levels(device);
            let white = 0xFF_FFFF;
            let corners = [(0, 0, (0, 8, white)), (32, 0, (8, 0, white))];
            bench
                .draw_textured(&levels(3), RECTANGLES, &corners)
                .unwrap();
            assert_red(&bench, "turned", |_| red(32, false));
        },
    );
}

#[test]
fn the_bias_selects_and_mixes_the_levels() {
    software_gpu::run(
        "texture_levels::the_bias_selects_and_mixes_the_levels",
        |device| {
            for bias in (-20..=60).step_by(5) {
                for (mode, first) in [(0, 16), (CONSTANT, 0), (3, 0)] {
                    for mixes in [false, true] {
                        let mut bench = bench_with_levels(device);
                        let filter = USES_LEVELS | if mixes { MIXES_LEVELS } else { 0 };
                        let bias_bits = u32::from((bias as i8).cast_unsigned()) << 16;
                        let commands = [LEVEL_MODE | mode | bias_bits, FILTER | filter];
                        draw_square(&mut bench, &commands, (16, 16));
                        let name = format!("mode {mode}, bias {bias}, mixes {mixes}");
                        assert_red(&bench, &name, |_| red(first + bias, mixes));
                    }
                }
            }
        },
    );
}

#[test]
fn only_a_filter_with_levels_uses_them() {
    software_gpu::run(
        "texture_levels::only_a_filter_with_levels_uses_them",
        |device| {
            let mut bench = bench_with_levels(device);
            draw_square(&mut bench, &[FILTER | MIXES_LEVELS], (64, 64));
            assert_red(&bench, "no levels", |_| red(0, false));
        },
    );
}

fn vertex(position: [f32; 3], texture: [f32; 2]) -> Vertex {
    Vertex {
        position,
        texture,
        color: [255; 4],
        ..Vertex::default()
    }
}

/// W of a vertex is its Z.
fn perspective() -> Vec<u32> {
    let mut projection = [0.0; 16];
    (projection[0], projection[5], projection[11]) = (1.0, 1.0, 1.0);
    [identity(), matrix(PROJECTION, &projection)].concat()
}

/// The level is log2(slope) - log2(1 / W) + 1.
#[test]
fn the_slope_and_the_distance_select_the_level() {
    software_gpu::run(
        "texture_levels::the_slope_and_the_distance_select_the_level",
        |device| {
            for (w, slope) in [(1.0, 0.5), (1.0, 1.0), (2.0, 1.0), (4.0, 0.7), (0.5, 3.0)] {
                let mut bench = bench_with_levels(device);
                let slope_command = float(0xD0, slope);
                let commands = [
                    LEVEL_MODE | SLOPE,
                    slope_command,
                    FILTER | USES_LEVELS | MIXES_LEVELS,
                ];
                let commands = [&perspective()[..], &levels(3), &commands].concat();
                let corners = [
                    vertex([-w, -w, w], [0.0; 2]),
                    vertex([0.0, 0.0, w], [1.0; 2]),
                ];
                draw(&mut bench, &commands, &corners, RECTANGLES | 2);
                let level = 16 + logarithm(slope) - logarithm(1.0 / w);
                assert_red(&bench, &format!("W {w}, slope {slope}"), |_| {
                    red(level, true)
                });
            }
        },
    );
}

/// W changes from 1 to 2 with X, so each column has a different level.
#[test]
fn a_perspective_changes_the_level() {
    software_gpu::run(
        "texture_levels::a_perspective_changes_the_level",
        |device| {
            let mut bench = bench_with_levels(device);
            let commands = [FILTER | USES_LEVELS | MIXES_LEVELS];
            let commands = [&perspective()[..], &levels(3), &commands].concat();
            // The number gives no level that is on the limit of 1/16.
            let end = 4.9;
            let corners = [
                vertex([-1.0, -1.0, 1.0], [0.0; 2]),
                vertex([2.0, 2.0, 2.0], [end; 2]),
            ];
            draw(&mut bench, &commands, &corners, RECTANGLES | 2);
            bench.assert_pixels("perspective", |x, _| {
                // U / W and V / W change from 0 to end / 2 in 16 pixels. A texture has 8 texels.
                let change = end / 2.0 * 8.0 / 16.0;
                let inverse_w = 1.0 - (f32::from(x as u16) + 0.5) / 32.0;
                OLD & 0xFF00_0000 | red(logarithm(change) - logarithm(inverse_w), true)
            });
        },
    );
}

/// Compares each pixel of a triangle with the level of the reference, and counts the pixels.
fn assert_levels(bench: &Bench, corners: [Vertex; 3], name: &str) -> u32 {
    let vertices = corners.map(|vertex| transform(&vertex, bench.state()));
    let flat = triangle(&vertices, bench.state());
    let [corners] = flat.as_chunks().0 else {
        return 0;
    };
    let corners: [_; 3] = corners.each_ref().map(corner);
    let mut count = 0;
    for (x, y) in (0..SIDE * SIDE).map(|at| (at % SIDE, at / SIDE)) {
        let found = bench.pixel(x, y);
        if found == OLD {
            continue;
        }
        let level = 16 + logarithm(0.6) - logarithm(level_q(&corners, center(x, y)));
        assert_eq!(found, drawn(red(level, true)), "{name}: ({x}, {y})");
        count += 1;
    }
    count
}

fn levels_from_q() -> Vec<u32> {
    let filter = FILTER | USES_LEVELS | MIXES_LEVELS;
    let commands = [LEVEL_MODE | SLOPE, float(0xD0, 0.6), filter];
    [&perspective()[..], &levels(3), &commands].concat()
}

/// The levels are different by 4 in the red for each 1/16, so a wrong Q is visible.
#[test]
fn four_pixels_of_a_triangle_have_the_same_level() {
    software_gpu::run(
        "texture_levels::four_pixels_of_a_triangle_have_the_same_level",
        |device| {
            let mut bench = bench_with_levels(device);
            let commands = levels_from_q();
            let mut count = 0;
            for seed in 1..=300 {
                let mut random = Random(seed);
                bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                let corners = [(); 3].map(|()| {
                    let w = 3.5 + random.float(2.5);
                    vertex([random.float(1.5) * w, random.float(1.5) * w, w], [0.0; 2])
                });
                draw(&mut bench, &commands, &corners, TRIANGLES | 3);
                count += assert_levels(&bench, corners, &format!("seed {seed}"));
            }
            assert!(count > 3000, "{count} pixels");
        },
    );
}

/// The centers of one line of pixels are exactly on the upper side, so they are in the triangle.
#[test]
fn a_pixel_on_the_upper_side_can_give_the_level() {
    software_gpu::run(
        "texture_levels::a_pixel_on_the_upper_side_can_give_the_level",
        |device| {
            let mut bench = bench_with_levels(device);
            // The center of line 4 on the screen. W is a power of 2, so the division is exact.
            let top = (4.5 - 8.0) / 8.0;
            let corners = [[-1.0, top, 1.0], [1.0, top, 4.0], [0.0, 1.0, 2.0]]
                .map(|[x, y, w]| vertex([x * w, y * w, w], [0.0; 2]));
            draw(&mut bench, &levels_from_q(), &corners, TRIANGLES | 3);
            for x in 0..SIDE {
                assert_ne!(bench.pixel(x, 4), OLD, "({x}, 4)");
            }
            assert_levels(&bench, corners, "upper side");
        },
    );
}

/// Level 1 has 4 x 4 texels, and their red is 16 * column.
#[test]
fn each_level_has_its_own_picture() {
    software_gpu::run("texture_levels::each_level_has_its_own_picture", |device| {
        let columns: Vec<u32> = (0..64).map(|at| at % 16 * 16).collect();
        let level_1 = LEVEL_MODE | CONSTANT | 16 << 16;
        for (filter, clamp, expected) in [
            (0, 0, [0, 0, 16, 16, 32, 32, 48, 48]),
            (LINEAR, 0, [12, 4, 12, 20, 28, 36, 44, 36]),
            (LINEAR, 0x101, [0, 4, 12, 20, 28, 36, 44, 48]),
        ] {
            let mut bench = bench_with_levels(device);
            bench.store(TEXTURE + LEVEL_STEP, &columns);
            let commands = [level_1, FILTER | USES_LEVELS | filter, 0xC700_0000 | clamp];
            draw_square(&mut bench, &commands, (8, 8));
            let name = format!("filter {filter:#x}, clamp {clamp:#x}");
            assert_red(&bench, &name, |x| expected[x as usize]);
        }
    });
}

/// The number of the level is above the bits of the index. After the end of the palette, the color
/// number starts at 0 again.
#[test]
fn each_level_can_have_its_own_palette() {
    software_gpu::run(
        "texture_levels::each_level_can_have_its_own_palette",
        |device| {
            const SEPARATE: u32 = 0xC203_0100;
            const COLORS_16: u32 = 0xC500_FF00;
            const COLORS_32: u32 = 0xC500_FF03;
            for (format, colors, mode, expected) in [
                (4, COLORS_32, SEPARATE, [0, 16, 32, 48]),
                (4, COLORS_32, 0xC203_0000, [0; 4]),
                (5, COLORS_32, SEPARATE, [0; 4]),
                (5, COLORS_16, SEPARATE, [0, 0x100, 0, 0x100]),
            ] {
                let mut bench = Bench::new(device);
                // The red of a color is its number. A color of 16 bits has only 5 bits of red.
                let colors_32: Vec<u32> = (0..256).collect();
                let colors_16: Vec<u32> = (0..256)
                    .map(|at| if at < 128 { 0 } else { 0x1F_001F })
                    .collect();
                let is_16 = colors == COLORS_16;
                bench.store(PALETTE, if is_16 { &colors_16 } else { &colors_32 });
                for (level, number) in (0..4_u32).zip(expected) {
                    let commands = [
                        &levels(format)[..],
                        &[0xB000_9000, 0xB108_0000, colors, 0xC400_0020, mode],
                        &[LEVEL_MODE | CONSTANT | (level * 16) << 16],
                    ];
                    let corners = [(0, 0, (0, 0, 0)), (8, 8, (8, 8, 0))];
                    bench
                        .draw_textured(&commands.concat(), RECTANGLES, &corners)
                        .unwrap();
                    let red = if is_16 {
                        u32::from(number != 0) * 255
                    } else {
                        number
                    };
                    let name = format!("format {format}, {colors:#x}, {mode:#x}, level {level}");
                    assert_red(&bench, &name, |_| red);
                }
            }
        },
    );
}
