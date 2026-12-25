//! The rules are in docs/hardware/graphics-engine.md#dithering.

use crate::{
    bench::{Bench, FORMAT_8888, OLD, RECTANGLES, SIDE, TARGET},
    software_gpu,
};
use psp_core::address::PhysAddr;

const DITHER_ON: u32 = 0x2000_0001;
const CLEAR_COLOR: u32 = 0xD300_0101;
const INVERT: [u32; 2] = [0x2800_0001, 0xE600_000C];
/// The factors are 255, so the result is the new color + the old color.
const ADD: [u32; 4] = [0x2100_0001, 0xDF00_00AA, 0xE0FF_FFFF, 0xE1FF_FFFF];
/// The old color - the new color.
const SUBTRACT: [u32; 4] = [0x2100_0001, 0xDF00_02AA, 0xE0FF_FFFF, 0xE1FF_FFFF];

/// The first index is Y.
const MATRIX: [[i32; 4]; 4] = [
    [-8, 0, -6, 2],
    [4, -4, 6, -2],
    [-5, 3, -7, 1],
    [7, -1, 5, -3],
];

fn dithering() -> Vec<u32> {
    let row = |(number, row): (u32, [i32; 4])| {
        let values = (0..)
            .zip(row)
            .map(|(at, value)| (value as u32 & 15) << (at * 4));
        number << 24 | values.sum::<u32>()
    };
    let mut commands: Vec<u32> = (0xE2..).zip(MATRIX).map(row).collect();
    commands.push(DITHER_ON);
    commands
}

/// Draws a rectangle on all pixels.
fn draw_all(bench: &mut Bench, commands: &[u32], color: [i32; 3]) {
    let [red, green, blue] = color.map(|color| color as u32);
    let color = 0x8000_0000 | blue << 16 | green << 8 | red;
    let corners = [(0, 0, 0), (SIDE as i16, SIDE as i16, color)];
    let commands = [&dithering()[..], commands].concat();
    bench.draw(&commands, RECTANGLES, &corners).unwrap();
}

/// The function gives one color from its number, 0 to 2, and the dither value of the pixel.
fn assert_colors(bench: &Bench, name: &str, expected: impl Fn(usize, i32) -> i32) {
    bench.assert_pixels(name, |x, y| {
        let value = MATRIX[y as usize % 4][x as usize % 4];
        let [red, green, blue] = [0, 1, 2].map(|at| expected(at, value) as u32);
        OLD & 0xFF00_0000 | blue << 16 | green << 8 | red
    });
}

#[test]
fn each_pixel_adds_its_value_to_the_color() {
    software_gpu::run(
        "dithering::each_pixel_adds_its_value_to_the_color",
        |device| {
            let color = [3, 100, 252];
            for (name, commands) in [("draw", vec![]), ("clear mode", vec![CLEAR_COLOR])] {
                let mut bench = Bench::new(device);
                draw_all(&mut bench, &commands, color);
                assert_colors(&bench, name, |at, value| (color[at] + value).clamp(0, 255));
            }
        },
    );
}

/// The old color is 16, 32 and 48. A limit before the dither value would give a different result.
#[test]
fn the_value_comes_after_the_blending() {
    software_gpu::run("dithering::the_value_comes_after_the_blending", |device| {
        let old = [16, 32, 48];
        let color = [1, 30, 255];
        for (name, commands, sign) in [("add", ADD, 1), ("subtract", SUBTRACT, -1)] {
            let mut bench = Bench::new(device);
            draw_all(&mut bench, &commands, color);
            assert_colors(&bench, name, |at, value| {
                (old[at] + sign * color[at] + value).clamp(0, 255)
            });
        }
    });
}

#[test]
fn the_value_comes_before_the_logic_operation() {
    software_gpu::run(
        "dithering::the_value_comes_before_the_logic_operation",
        |device| {
            let color = [3, 100, 252];
            let mut bench = Bench::new(device);
            draw_all(&mut bench, &INVERT, color);
            assert_colors(&bench, "inverse", |at, value| {
                255 - (color[at] + value).clamp(0, 255)
            });
        },
    );
}

/// The colors have 5 bits.
#[test]
fn the_format_drops_the_low_bits_after_the_value() {
    software_gpu::run(
        "dithering::the_format_drops_the_low_bits_after_the_value",
        |device| {
            let mut bench = Bench::new(device);
            bench.store(TARGET, &[0; (SIDE * SIDE / 2) as usize]);
            let format = FORMAT_8888 & !3 | 1;
            draw_all(&mut bench, &[format], [3, 100, 252]);
            for at in 0..SIDE * SIDE {
                let value = MATRIX[(at / SIDE % 4) as usize][(at % 4) as usize];
                let [red, green, blue] =
                    [3, 100, 252].map(|color: i32| (color + value).clamp(0, 255) as u16 >> 3);
                let bytes = bench.memory.read(PhysAddr(TARGET + at * 2)).unwrap();
                let expected = blue << 10 | green << 5 | red;
                assert_eq!(u16::from_le_bytes(bytes), expected, "the pixel {at}");
            }
        },
    );
}
