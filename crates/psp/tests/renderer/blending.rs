//! The formulas are in docs/hardware/graphics-engine.md#blending.

use crate::{
    bench::{Bench, Corner, RECTANGLES, SIDE, TARGET},
    software_gpu,
};
use sdl3::gpu::Device;

const BLEND_ON: u32 = 0x2100_0001;
const LOGIC_ON: u32 = 0x2800_0001;
const FIXED_SOURCE: u32 = 0x33_CC80;
const FIXED_DESTINATION: u32 = 0xE0_4001;
const ADD: u32 = 0;
const SOURCE_ALPHA: u32 = 2;
const INVERSE_SOURCE_ALPHA: u32 = 3;
const FIXED: u32 = 10;

/// Red, green, blue and alpha.
type Color = [i32; 4];

fn blend(operation: u32, source: u32, destination: u32) -> [u32; 4] {
    [
        BLEND_ON,
        0xDF00_0000 | operation << 8 | destination << 4 | source,
        0xE000_0000 | FIXED_SOURCE,
        0xE100_0000 | FIXED_DESTINATION,
    ]
}

fn color(number: u32) -> Color {
    number.to_le_bytes().map(i32::from)
}

/// The factor of each color. `other` is the color of the other side.
fn factor(number: u32, other: Color, source: Color, old: Color, fixed: u32) -> Color {
    let double = |alpha: i32| 2 * alpha;
    match number {
        0 => other,
        1 => other.map(|color| 255 - color),
        2 => [source[3]; 4],
        3 => [255 - source[3]; 4],
        4 => [old[3]; 4],
        5 => [255 - old[3]; 4],
        6 => [double(source[3]); 4],
        7 => [255 - double(source[3]).min(255); 4],
        8 => [double(old[3]); 4],
        9 => [255 - double(old[3]).min(255); 4],
        _ => color(fixed),
    }
}

/// The new red, green and blue. Alpha does not change.
fn expected(operation: u32, factors: [u32; 2], source: u32, old: u32) -> u32 {
    let (source, old) = (color(source), color(old));
    let source_factor = factor(factors[0], old, source, old, FIXED_SOURCE);
    let old_factor = factor(factors[1], source, source, old, FIXED_DESTINATION);
    let mixed = [0, 1, 2].map(|at| {
        let new = (2 * source[at] + 1) * (2 * source_factor[at] + 1) / 1024;
        let present = (2 * old[at] + 1) * (2 * old_factor[at] + 1) / 1024;
        let result = match operation {
            0 => new + present,
            1 => new - present,
            2 => present - new,
            3 => source[at].min(old[at]),
            4 => source[at].max(old[at]),
            5 => (source[at] - old[at]).abs(),
            _ => source[at],
        };
        result.clamp(0, 255) as u32
    });
    mixed[0] | mixed[1] << 8 | mixed[2] << 16 | (old[3] as u32) << 24
}

/// Different numbers for each pixel. The first ones have only 0 and 255.
fn mixed_color(at: u32, step: u32) -> u32 {
    let bits = [0, 1, 2, 3].map(|bit| ((at / step) >> bit & 1) * 255);
    match at {
        0..64 => bits[0] | bits[1] << 8 | bits[2] << 16 | bits[3] << 24,
        _ => at.wrapping_mul(0x9E37_79B1).rotate_left(step),
    }
}

/// Draws one rectangle on each pixel, with a different new and old color.
fn assert_all(device: &Device, name: &str, commands: &[u32], expected: impl Fn(u32, u32) -> u32) {
    let mut bench = Bench::new(device);
    let count = SIDE * SIDE;
    let (new, old) = (|at| mixed_color(at, 1), |at| mixed_color(at, 5));
    let before: Vec<u32> = (0..count).map(old).collect();
    bench.store(TARGET, &before);
    let corners: Vec<Corner> = (0..count)
        .flat_map(|at| {
            let (x, y) = ((at % SIDE) as i16, (at / SIDE) as i16);
            [(x, y, 0), (x + 1, y + 1, new(at))]
        })
        .collect();
    bench.draw(commands, RECTANGLES, &corners).unwrap();
    for at in 0..count {
        let (found, right) = (
            bench.pixel(at % SIDE, at / SIDE),
            expected(new(at), old(at)),
        );
        let colors = (new(at), old(at));
        assert_eq!(
            found, right,
            "{name}: {colors:x?} gives {found:#x}, not {right:#x}"
        );
    }
}

#[test]
fn each_factor_has_its_value() {
    software_gpu::run("blending::each_factor_has_its_value", |device| {
        for (source, destination) in (0..144).map(|number| (number % 12, number / 12)) {
            let name = format!("the factors {source} and {destination}");
            let commands = blend(ADD, source, destination);
            assert_all(device, &name, &commands, |new, old| {
                expected(ADD, [source, destination], new, old)
            });
        }
    });
}

#[test]
fn each_operation_mixes_the_colors() {
    software_gpu::run("blending::each_operation_mixes_the_colors", |device| {
        for operation in 0..8 {
            for factors in [[SOURCE_ALPHA, INVERSE_SOURCE_ALPHA], [FIXED, FIXED], [0, 9]] {
                let name = format!("operation {operation} with {factors:?}");
                let commands = blend(operation, factors[0], factors[1]);
                assert_all(device, &name, &commands, |new, old| {
                    expected(operation, factors, new, old)
                });
            }
        }
    });
}

#[test]
fn each_logic_operation_mixes_the_bits() {
    software_gpu::run("blending::each_logic_operation_mixes_the_bits", |device| {
        let operations: [fn(u32, u32) -> u32; 16] = [
            |_, _| 0,
            |new, old| new & old,
            |new, old| new & !old,
            |new, _| new,
            |new, old| !new & old,
            |_, old| old,
            |new, old| new ^ old,
            |new, old| new | old,
            |new, old| !(new | old),
            |new, old| !(new ^ old),
            |_, old| !old,
            |new, old| new | !old,
            |new, _| !new,
            |new, old| !new | old,
            |new, old| !(new & old),
            |_, _| u32::MAX,
        ];
        for (number, operation) in (0..).zip(operations) {
            let commands = [LOGIC_ON, 0xE600_0000 | number];
            assert_all(device, &format!("logic {number}"), &commands, |new, old| {
                operation(new, old) & 0xFF_FFFF | old & 0xFF00_0000
            });
        }
        // The logic operation is after the blending.
        let commands = [&blend(ADD, FIXED, FIXED)[..], &[LOGIC_ON, 0xE600_0006]].concat();
        assert_all(device, "after blending", &commands, |new, old| {
            expected(ADD, [FIXED, FIXED], new, old) ^ old & 0xFF_FFFF
        });
    });
}

/// The second rectangle reads the short color of the first one, also in one draw.
#[test]
fn blending_reads_the_color_of_the_format() {
    software_gpu::run(
        "blending::blending_reads_the_color_of_the_format",
        |device| {
            // Each format has its bits, and an old pixel without a color.
            for (format, bits) in [(0, [5, 6, 5]), (1, [5; 3]), (2, [4; 3]), (3, [8; 3])] {
                let mut bench = Bench::new(device);
                bench.store(TARGET, &[0; 4]);
                // The factors are 255 and 255, so the renderer adds the colors.
                let commands = [
                    0xD200_0000 | format,
                    BLEND_ON,
                    0xDF00_00AA,
                    0xE0FF_FFFF,
                    0xE1FF_FFFF,
                ];
                let color = 0x0F_1D2B;
                let corners = [
                    (0, 0, 0),
                    (1, 1, color),
                    (0, 0, 0),
                    (1, 1, color),
                    (0, 0, 0),
                    (1, 1, color),
                ];
                bench.draw(&commands, RECTANGLES, &corners).unwrap();
                let short = |value: u32, bits: u32| {
                    let high = value >> (8 - bits) << (8 - bits);
                    high | high >> bits
                };
                let mut shift = 0;
                for (at, bits) in bits.into_iter().enumerate() {
                    let new = u32::from(color.to_le_bytes()[at]);
                    let sum = (0..3).fold(0, |old, _| short(old + new, bits));
                    let found = bench.pixel(0, 0) >> shift & ((1 << bits) - 1);
                    assert_eq!(found, sum >> (8 - bits), "format {format}, color {at}");
                    shift += bits;
                }
            }
        },
    );
}

#[test]
fn a_draw_that_ignores_the_old_colors_makes_no_copy() {
    software_gpu::run(
        "blending::a_draw_that_ignores_the_old_colors_makes_no_copy",
        |device| {
            let replace = [BLEND_ON, 0xDF00_00AA, 0xE0FF_FFFF, 0xE100_0000];
            let source_alpha = [BLEND_ON, 0xDF00_00A2, 0xE100_0000];
            let cases = [
                (&replace[..], 0),
                (&source_alpha, 0),
                // An operation that does not exist.
                (&[BLEND_ON, 0xDF00_0632], 0),
                (&[LOGIC_ON, 0xE600_0003], 0),
                (&[LOGIC_ON, 0xE600_000C], 0),
                (&[LOGIC_ON, 0xE600_0005], 32),
                (&[BLEND_ON, 0xDF00_0032], 32),
                // The source factor is the old color.
                (&[BLEND_ON, 0xDF00_00A0, 0xE100_0000], 32),
                // Clear mode has no blending.
                (&[BLEND_ON, 0xDF00_0032, LOGIC_ON, 0xD300_0101], 0),
            ];
            for (commands, copied) in cases {
                let mut bench = Bench::new(device);
                let corners = [(0, 0, 0), (4, 4, 0), (0, 0, 0), (4, 4, 0)];
                bench.draw(commands, RECTANGLES, &corners).unwrap();
                assert_eq!(
                    bench.renderer.borrow().copied_pixels(),
                    copied,
                    "{commands:x?}"
                );
            }
        },
    );
}

/// Adds the new color, multiplied by a factor, to the full old color.
fn addition(source_factor: u32) -> [u32; 4] {
    [
        BLEND_ON,
        0xDF00_0000 | FIXED << 4 | source_factor,
        0xE000_0000 | FIXED_SOURCE,
        0xE1FF_FFFF,
    ]
}

/// This stencil test changes nothing, but the renderer must copy the old colors for it.
const WITH_COPY: [u32; 3] = [0x2400_0001, 0xDCFF_0001, 0xDD00_0000];

/// The GPU adds the colors without a copy. All pairs of an old and a new value have the same
/// result as with a copy.
#[test]
fn an_addition_needs_no_copy() {
    software_gpu::run("blending::an_addition_needs_no_copy", |device| {
        let old: Vec<u32> = (0..256)
            .map(|value| (value * 0x1_0101) | 0x5A00_0000)
            .collect();
        let draw = |bench: &mut Bench, commands: &[u32], corners: &[Corner]| {
            bench.store(TARGET, &old);
            bench.draw(commands, RECTANGLES, corners).unwrap();
        };
        let (mut added, mut copied) = (Bench::new(device), Bench::new(device));
        let side = SIDE as i16;
        // With the last factor, the new part is equal to the new color.
        let factors =
            [SOURCE_ALPHA, INVERSE_SOURCE_ALPHA, 6, 7, FIXED].map(|it| (it, FIXED_SOURCE));
        let factors = factors.into_iter().chain([(FIXED, 0xFF_FFFF)]);
        for value in 0..=255 {
            // The alpha is different for each value, and the three colors are different.
            let new =
                value | (255 - value) << 8 | (value * 7 % 256) << 16 | (value * 3 % 256) << 24;
            for (factor, fixed) in factors.clone() {
                // The second rectangle covers a part of the first one.
                let corners = [(0, 0, 0), (side, side, new), (3, 3, 0), (side, 9, new)];
                let mut commands = addition(factor).to_vec();
                commands.push(0xE000_0000 | fixed);
                draw(&mut added, &commands, &corners);
                commands.extend(WITH_COPY);
                draw(&mut copied, &commands, &corners);
                added.assert_pixels(&format!("{new:#x}, factor {factor}, {fixed:#x}"), |x, y| {
                    copied.pixel(x, y)
                });
            }
        }
        assert_eq!(added.renderer.borrow().copied_pixels(), 0);
        assert_ne!(copied.renderer.borrow().copied_pixels(), 0);
    });
}

#[test]
fn an_addition_with_a_different_use_of_the_old_color_makes_a_copy() {
    software_gpu::run(
        "blending::an_addition_with_a_different_use_of_the_old_color_makes_a_copy",
        |device| {
            let add = addition(SOURCE_ALPHA);
            let cases = [
                (add.to_vec(), 0),
                ([&add[..], &WITH_COPY].concat(), 16),
                ([&add[..], &[LOGIC_ON, 0xE600_0006]].concat(), 16),
                // The write mask keeps single bits, or a full color.
                ([&add[..], &[0xE800_000F]].concat(), 16),
                ([&add[..], &[0xE800_00FF]].concat(), 0),
                ([&add[..], &[0xE1FF_FFFE]].concat(), 16),
                // The formats with 16 bits have less than 8 bits for a color.
                ([&add[..], &[0xD200_0000]].concat(), 16),
                ([&add[..], &[0xD200_0001]].concat(), 16),
                ([&add[..], &[0xD200_0002]].concat(), 16),
                // The source factor is the old color or the old alpha.
                (addition(0).to_vec(), 16),
                (addition(4).to_vec(), 16),
                // The two subtractions.
                ([&add[..], &[0xDF00_01A2]].concat(), 16),
                ([&add[..], &[0xDF00_02A2]].concat(), 16),
            ];
            for (commands, pixels) in cases {
                let mut bench = Bench::new(device);
                bench
                    .draw(&commands, RECTANGLES, &[(0, 0, 0), (4, 4, 0x80FF_FFFF)])
                    .unwrap();
                let copied = bench.renderer.borrow().copied_pixels();
                assert_eq!(copied, pixels, "{commands:x?}");
            }
        },
    );
}
