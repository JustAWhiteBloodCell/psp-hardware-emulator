//! The commands `0xF0` to `0xF9`. The switches come from command `0xF7`.
//! The rules are in docs/hardware/graphics-engine.md#single-vertex.

use crate::{
    bench::{Bench, FORMAT_8888, OLD, SIDE, drawn},
    software_gpu,
};

const DRAW: u32 = 0xF700_0000;
const NEXT: u32 = DRAW | 7 << 8;
const TRIANGLE_FAN: u32 = 5 << 8;
const RECTANGLE: u32 = 6 << 8;
const SMOOTH: u32 = 1 << 18;
const CULLED: u32 = 1 << 19;
const ORDER: u32 = 1 << 20;
const TEXTURE: u32 = 1 << 21;
const FOG: u32 = 1 << 22;
const DITHER: u32 = 1 << 23;
/// No through mode. The offset is the start of the coordinates.
const MODEL: [u32; 3] = [0x1200_0000, 0x4C00_8000, 0x4D00_8000];
const COLOR: u32 = 0x20_4060;
const CLEAR_COLOR: u32 = 0xD300_0101;
const SEPARATE_COLORS: u32 = 0x5E00_0001;

/// All switches of the usual shapes are on, and they must have no effect.
const USUAL_SWITCHES: [u32; 7] = [
    0x5000_0001,
    0x1D00_0001,
    0x9B00_0000,
    0x1E00_0001,
    0x1F00_0001,
    0x2000_0001,
    0x2500_0001,
];

fn place(x: u32, y: u32) -> [u32; 2] {
    [0xF000_8000 + x * 16, 0xF100_8000 + y * 16]
}

/// Each corner has its commands before its position. The switches are those of the first corner.
fn shape(first: u32, corners: &[(u32, u32, u32)]) -> Vec<u32> {
    let draws = std::iter::once(DRAW | first).chain(std::iter::repeat(NEXT));
    let corners = corners.iter().zip(draws);
    corners
        .flat_map(|(&(x, y, command), draw)| [&[command][..], &place(x, y), &[draw]].concat())
        .collect()
}

/// A rectangle on all pixels.
fn all(switches: u32) -> Vec<u32> {
    let color = 0xF600_0000 | COLOR;
    shape(RECTANGLE | switches, &[(0, 0, color), (SIDE, SIDE, color)])
}

fn run(device: &sdl3::gpu::Device, parts: &[&[u32]]) -> Bench {
    let mut bench = Bench::new(device);
    bench
        .run(&[&USUAL_SWITCHES, &parts.concat()[..]].concat())
        .unwrap();
    bench
}

#[test]
fn a_shape_ignores_the_usual_switches() {
    software_gpu::run(
        "single_vertex::a_shape_ignores_the_usual_switches",
        |device| {
            for mode in [&[][..], &MODEL] {
                let bench = run(device, &[mode, &all(0)]);
                bench.assert_pixels("a rectangle", |_, _| drawn(COLOR));
            }
        },
    );
}

#[test]
fn a_switch_selects_smooth_shading() {
    software_gpu::run("single_vertex::a_switch_selects_smooth_shading", |device| {
        let corners = [
            (0, 0, 0xF600_0000),
            (16, 0, 0xF600_00FF),
            (0, 16, 0xF600_FF00),
        ];
        for (switches, expected) in [(0, 0xFF00), (SMOOTH, 55 | 23 << 8)] {
            let bench = run(device, &[&shape(TRIANGLE_FAN | switches, &corners)]);
            assert_eq!(bench.pixel(3, 1), drawn(expected));
        }
    });
}

#[test]
fn two_switches_select_the_culling() {
    software_gpu::run("single_vertex::two_switches_select_the_culling", |device| {
        let color = 0xF600_0000 | COLOR;
        let clockwise = [
            (0, 0, color),
            (16, 0, color),
            (16, 16, color),
            (0, 16, color),
        ];
        let mut reversed = clockwise;
        reversed.reverse();
        for (switches, corners, is_drawn) in [
            (CULLED, clockwise, false),
            (CULLED, reversed, true),
            (CULLED | ORDER, clockwise, true),
            (CULLED | ORDER, reversed, false),
            (ORDER, reversed, true),
        ] {
            let bench = run(device, &[&shape(TRIANGLE_FAN | switches, &corners)]);
            let expected = if is_drawn { drawn(COLOR) } else { OLD };
            assert_eq!(bench.pixel(3, 5), expected, "{switches:#x}");
        }
    });
}

/// 1 is the end of the texture. The scale of the texture has no effect.
#[test]
fn a_switch_selects_the_texture() {
    const TEXTURE_DATA: u32 = 0x0801_0000;
    software_gpu::run("single_vertex::a_switch_selects_the_texture", |device| {
        let mut bench = Bench::new(device);
        let texels: Vec<u32> = (0..16).map(|texel| 0xFF10_0000 | texel).collect();
        bench.store(TEXTURE_DATA, &texels);
        let texture = [
            0xA001_0000,
            0xA808_0004,
            0xB800_0202,
            0xC200_0000,
            0xC300_0003,
            0xC600_0000,
            0xC900_0103,
            0x4840_0000,
            0x4940_0000,
            0xF53F_8000,
        ];
        let [left, top] = [0xF300_0000, 0xF400_0000];
        let ends = [left | 0x3F_8000, top | 0x3F_8000];
        let first = [
            &[left, top][..],
            &place(0, 0),
            &[DRAW | RECTANGLE | TEXTURE],
        ]
        .concat();
        let second = [&ends[..], &place(16, 16), &[NEXT]].concat();
        bench
            .run(&[&MODEL[..], &texture, &first, &second].concat())
            .unwrap();
        bench.assert_pixels("a texture", |x, y| drawn(0x10_0000 + y / 4 * 4 + x / 4));
    });
}

/// The console gives these colors in the test `commands/fog` of pspautotests.
#[test]
fn a_switch_selects_the_fog_of_the_vertex() {
    software_gpu::run(
        "single_vertex::a_switch_selects_the_fog_of_the_vertex",
        |device| {
            for (level, switches, expected) in [
                (0, FOG, 0xFF_FFFF),
                (0x80, FOG, 0xC3_C3C3),
                (0xFF, FOG, 0x88_8888),
                (0x80, 0, 0x88_8888),
            ] {
                let color = 0xF688_8888;
                let corners = [(0, 0, color), (SIDE, SIDE, color)];
                let fog = [0xCFFF_FFFF, 0xF800_0000 | level];
                let shape = shape(RECTANGLE | switches, &corners);
                let bench = run(device, &[&MODEL, &fog, &shape]);
                bench.assert_pixels(&format!("the fog {level}"), |_, _| drawn(expected));
                let bench = run(device, &[&fog, &shape]);
                bench.assert_pixels("through mode", |_, _| drawn(0x88_8888));
            }
        },
    );
}

#[test]
fn a_switch_selects_dithering() {
    software_gpu::run("single_vertex::a_switch_selects_dithering", |device| {
        let matrix = [0xE200_7777, 0xE300_7777, 0xE400_7777, 0xE500_7777];
        for (switches, expected) in [(0, COLOR), (DITHER, COLOR + 0x07_0707)] {
            let bench = run(device, &[&[FORMAT_8888], &matrix, &all(switches)]);
            bench.assert_pixels("a rectangle", |_, _| drawn(expected));
        }
    });
}

#[test]
fn the_vertex_has_its_second_color() {
    software_gpu::run("single_vertex::the_vertex_has_its_second_color", |device| {
        let second = [SEPARATE_COLORS, 0xF901_0203];
        for (mode, expected) in [
            (&MODEL[..], COLOR + 0x01_0203),
            (&[][..], COLOR),
            (&[MODEL[0], MODEL[1], MODEL[2], CLEAR_COLOR], COLOR),
        ] {
            let bench = run(device, &[mode, &second, &all(0)]);
            bench.assert_pixels("a rectangle", |_, _| drawn(expected));
        }
    });
}

/// Without smooth shading, the last vertex gives the two colors. The fog changes in the two cases.
#[test]
fn the_second_color_has_the_shading_of_the_shape() {
    const FOG_COLOR: u32 = 0xCF00_0000;
    const LINE: u32 = 1 << 8;
    software_gpu::run(
        "single_vertex::the_second_color_has_the_shading_of_the_shape",
        |device| {
            let first = [0xF600_0000, 0xF9FF_0000, 0xF800_00FF];
            let last = [0xF600_00FF, 0xF900_FF00, 0xF800_0000];
            let draw = |switches| {
                let start = [&first[..], &place(0, 4), &[DRAW | LINE | FOG | switches]].concat();
                let end = [&last[..], &place(16, 4), &[NEXT]].concat();
                let bench = run(
                    device,
                    &[&MODEL, &[SEPARATE_COLORS, FOG_COLOR], &start, &end],
                );
                [2, 8, 13].map(|x| bench.pixel(x, 4).to_le_bytes())
            };
            let flat = draw(0);
            assert!(
                flat.iter()
                    .all(|&[red, green, blue, _]| red == green && blue == 0)
            );
            assert!(
                flat[0][0] > flat[1][0] && flat[1][0] > flat[2][0],
                "{flat:?}"
            );
            let smooth = draw(SMOOTH);
            assert!(
                smooth
                    .iter()
                    .all(|&[red, green, blue, _]| red == green && blue > 0)
            );
            assert!(smooth[0][2] > smooth[1][2] && smooth[1][2] > smooth[2][2]);
            // The color grows and the fog grows, so the middle is the brightest.
            assert!(smooth[1][0] > smooth[0][0] && smooth[1][0] > smooth[2][0]);
        },
    );
}

#[test]
fn the_last_corner_gives_the_second_color_of_a_flat_triangle() {
    software_gpu::run(
        "single_vertex::the_last_corner_gives_the_second_color_of_a_flat_triangle",
        |device| {
            let corners = [
                (0, 0, 0xF900_00FF),
                (16, 0, 0xF900_00FF),
                (0, 16, 0xF900_FF00),
            ];
            let shape = shape(TRIANGLE_FAN, &corners);
            let bench = run(device, &[&MODEL, &[SEPARATE_COLORS], &shape]);
            assert_eq!(bench.pixel(3, 3), drawn(0xFF00));
        },
    );
}
