use crate::{
    bench::{
        Bench, FORMAT_8888, OLD, RECTANGLES, SIDE, TARGET, TRIANGLE_FAN, TRIANGLE_STRIP, TRIANGLES,
        drawn, scissor_end,
    },
    software_gpu,
};
use psp_core::address::PhysAddr;
use sdl3::gpu::Device;

const COLOR: u32 = 0x8877_6655;
const SQUARE: [(i16, i16, u32); 2] = [(0, 0, 0), (4, 4, COLOR)];
const OLD_ALPHA: u32 = OLD >> 24;

const ALWAYS: u32 = 1;
const EQUAL: u32 = 2;
const LESS: u32 = 4;
const GREATER: u32 = 6;
/// Which comparisons pass if the left value is smaller, equal and larger.
const PASSES: [[bool; 3]; 8] = [
    [false, false, false],
    [true, true, true],
    [false, true, false],
    [true, false, true],
    [true, false, false],
    [true, true, false],
    [false, false, true],
    [false, true, true],
];

const KEEP: u32 = 0;
const ZERO: u32 = 1;
const REPLACE: u32 = 2;
const INVERT: u32 = 3;
const INCREMENT: u32 = 4;

fn alpha_test(comparison: u32, reference: u32, mask: u32) -> [u32; 2] {
    [
        0x2200_0001,
        0xDB00_0000 | mask << 16 | reference << 8 | comparison,
    ]
}

fn stencil_test(comparison: u32, reference: u32, mask: u32) -> [u32; 2] {
    [
        0x2400_0001,
        0xDC00_0000 | mask << 16 | reference << 8 | comparison,
    ]
}

/// The operations after a stencil failure, a depth failure and a pass.
fn operations(stencil_failure: u32, depth_failure: u32, pass: u32) -> u32 {
    0xDD00_0000 | pass << 16 | depth_failure << 8 | stencil_failure
}

/// Draws the square in a new bench and gives its first pixel.
fn pixel(device: &Device, commands: &[u32]) -> u32 {
    let mut bench = Bench::new(device);
    bench.draw(commands, RECTANGLES, &SQUARE).unwrap();
    bench.pixel(0, 0)
}

#[test]
fn the_alpha_test_has_the_new_alpha_on_the_left() {
    software_gpu::run(
        "pixel_tests::the_alpha_test_has_the_new_alpha_on_the_left",
        |device| {
            for (comparison, passes) in (0..).zip(PASSES) {
                for (reference, passes) in [0x89, 0x88, 0x87].into_iter().zip(passes) {
                    let found = pixel(device, &alpha_test(comparison, reference, 0xFF));
                    let expected = if passes { drawn(COLOR) } else { OLD };
                    assert_eq!(
                        found, expected,
                        "comparison {comparison} with {reference:#x}"
                    );
                }
            }
        },
    );
}

#[test]
fn the_mask_of_the_alpha_test_is_for_the_two_values() {
    software_gpu::run(
        "pixel_tests::the_mask_of_the_alpha_test_is_for_the_two_values",
        |device| {
            assert_eq!(pixel(device, &alpha_test(EQUAL, 0x8F, 0xF0)), drawn(COLOR));
            assert_eq!(pixel(device, &alpha_test(EQUAL, 0x8F, 0xF1)), OLD);
        },
    );
}

#[test]
fn the_color_test_compares_the_new_color() {
    software_gpu::run(
        "pixel_tests::the_color_test_compares_the_new_color",
        |device| {
            let same = COLOR & 0xFF_FFFF;
            for (comparison, reference, mask, passes) in [
                (0, same, 0xFF_FFFF, false),
                (1, 0, 0xFF_FFFF, true),
                (2, same, 0xFF_FFFF, true),
                (2, same ^ 1, 0xFF_FFFF, false),
                (2, same ^ 0x01_0000, 0xFF_FFFF, false),
                (2, same ^ 0x0F_0F0F, 0xF0_F0F0, true),
                (3, same, 0xFF_FFFF, false),
                (3, same ^ 0x0100, 0xFF_FFFF, true),
            ] {
                let commands = [
                    0x2700_0001,
                    0xD800_0000 | comparison,
                    0xD900_0000 | reference,
                    0xDA00_0000 | mask,
                ];
                let expected = if passes { drawn(COLOR) } else { OLD };
                let name = format!("comparison {comparison} with {reference:#x} and {mask:#x}");
                assert_eq!(pixel(device, &commands), expected, "{name}");
            }
        },
    );
}

#[test]
fn the_stencil_test_has_the_reference_on_the_left() {
    software_gpu::run(
        "pixel_tests::the_stencil_test_has_the_reference_on_the_left",
        |device| {
            for (comparison, passes) in (0..).zip(PASSES) {
                for (reference, passes) in (OLD_ALPHA - 1..).zip(passes) {
                    let found = pixel(device, &stencil_test(comparison, reference, 0xFF));
                    let expected = if passes { drawn(COLOR) } else { OLD };
                    assert_eq!(
                        found, expected,
                        "comparison {comparison} with {reference:#x}"
                    );
                }
            }
            // The mask is for the two values, but not for the value that the GE writes.
            let mut commands = stencil_test(EQUAL, 0x4F, 0xF0).to_vec();
            commands.push(operations(KEEP, KEEP, REPLACE));
            assert_eq!(pixel(device, &commands), COLOR & 0xFF_FFFF | 0x4F00_0000);
        },
    );
}

/// The bits of alpha are 8, 4 and 1.
#[test]
fn a_stencil_operation_uses_the_bits_of_the_format() {
    software_gpu::run(
        "pixel_tests::a_stencil_operation_uses_the_bits_of_the_format",
        |device| {
            let cases = [
                // The format, the reference, the old alpha, and the result of each operation.
                (3, 0x9A, 0x40, [0x40, 0, 0x9A, 0xBF, 0x41, 0x3F, 0x40, 0x40]),
                (3, 0x9A, 0xFF, [0xFF, 0, 0x9A, 0x00, 0xFF, 0xFE, 0xFF, 0xFF]),
                (3, 0x9A, 0x00, [0x00, 0, 0x9A, 0xFF, 0x01, 0x00, 0x00, 0x00]),
                (2, 0x9A, 0x4, [0x4, 0, 0x9, 0xB, 0x5, 0x3, 0x4, 0x4]),
                (2, 0x9A, 0xF, [0xF, 0, 0x9, 0x0, 0xF, 0xE, 0xF, 0xF]),
                (2, 0x9A, 0x0, [0x0, 0, 0x9, 0xF, 0x1, 0x0, 0x0, 0x0]),
                (1, 0x9A, 1, [1, 0, 1, 0, 1, 0, 1, 1]),
                (1, 0x7F, 0, [0, 0, 0, 1, 1, 0, 0, 0]),
            ];
            for (format, reference, old, results) in cases {
                let (bits, size) = [(0, 16), (1, 16), (4, 16), (8, 32)][format as usize];
                let first = old << (size - bits);
                for (operation, result) in (0..).zip(results) {
                    let mut bench = Bench::new(device);
                    bench.store(TARGET, &[first | first << (32 - size)]);
                    let [on, test] = stencil_test(ALWAYS, reference, 0xFF);
                    let format_command = 0xD200_0000 | format;
                    let commands = [format_command, on, test, operations(KEEP, KEEP, operation)];
                    bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
                    let found = bench.pixel(0, 0) >> (32 - bits);
                    assert_eq!(
                        found, result,
                        "format {format}, operation {operation} on {old:#x}"
                    );
                }
            }
        },
    );
}

/// Alpha has no bits in this format, so the stencil value is 0.
#[test]
fn a_format_without_alpha_has_the_stencil_value_0() {
    software_gpu::run(
        "pixel_tests::a_format_without_alpha_has_the_stencil_value_0",
        |device| {
            for (reference, expected) in [(0, 0x732A), (0xFF, OLD & 0xFFFF)] {
                let mut bench = Bench::new(device);
                let [on, test] = stencil_test(EQUAL, reference, 0xFF);
                let commands = [
                    0xD200_0000,
                    on,
                    test,
                    operations(INCREMENT, KEEP, INCREMENT),
                ];
                bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
                assert_eq!(bench.pixel(0, 0) & 0xFFFF, expected, "{reference:#x}");
            }
        },
    );
}

#[test]
fn each_result_of_the_stencil_and_depth_test_has_its_operation() {
    software_gpu::run(
        "pixel_tests::each_result_of_the_stencil_and_depth_test_has_its_operation",
        |device| {
            const DEPTHS: u32 = 0x0400_8000;
            let steps = operations(ZERO, INVERT, INCREMENT);
            let color = COLOR & 0xFF_FFFF;
            let old = OLD & 0xFF_FFFF;
            // The new depth is 5.
            for (stencil, depth, pixel, depth_after) in [
                (EQUAL, 6, color | 0x4100_0000, 5),
                (EQUAL, 5, old | 0xBF00_0000, 5),
                (EQUAL, 4, old | 0xBF00_0000, 4),
                (GREATER, 6, old, 6),
                (GREATER, 4, old, 4),
            ] {
                let mut bench = Bench::new(device);
                bench.store(DEPTHS, &[depth | depth << 16; (SIDE * 2) as usize]);
                let [on, test] = stencil_test(stencil, OLD_ALPHA, 0xFF);
                let buffer = [
                    0x9E00_8000,
                    0x9F00_0000 | SIDE,
                    0x2300_0001,
                    0xDE00_0000 | LESS,
                ];
                let commands = [&buffer[..], &[on, test, steps]].concat();
                let corners = SQUARE.map(|corner| (corner, 5));
                bench.draw_deep(&commands, RECTANGLES, &corners).unwrap();
                let found: [u8; 2] = bench.memory.read(PhysAddr(DEPTHS)).unwrap();
                let found = (bench.pixel(0, 0), u16::from_le_bytes(found));
                assert_eq!(
                    found,
                    (pixel, depth_after),
                    "stencil {stencil}, depth {depth}"
                );
            }
        },
    );
}

#[test]
fn a_pixel_without_the_alpha_test_changes_no_buffer() {
    software_gpu::run(
        "pixel_tests::a_pixel_without_the_alpha_test_changes_no_buffer",
        |device| {
            const DEPTHS: u32 = 0x0400_8000;
            let mut bench = Bench::new(device);
            let [alpha_on, alpha] = alpha_test(0, 0, 0xFF);
            let [on, test] = stencil_test(0, 0, 0xFF);
            let depth = [0x9E00_8000, 0x9F00_0000 | SIDE, 0x2300_0001, 0xDE00_0001];
            let commands = [
                &depth[..],
                &[alpha_on, alpha, on, test, operations(ZERO, ZERO, ZERO)],
            ];
            let corners = SQUARE.map(|corner| (corner, 5));
            bench
                .draw_deep(&commands.concat(), RECTANGLES, &corners)
                .unwrap();
            assert_eq!(bench.pixel(0, 0), OLD);
            assert_eq!(bench.memory.read(PhysAddr(DEPTHS)), Ok([0, 0]));
        },
    );
}

/// Each shape must see the alpha of the shapes before it.
#[test]
fn the_shapes_of_a_draw_count_in_the_stencil_buffer() {
    software_gpu::run(
        "pixel_tests::the_shapes_of_a_draw_count_in_the_stencil_buffer",
        |device| {
            let [on, test] = stencil_test(ALWAYS, 0, 0xFF);
            let commands = [on, test, operations(KEEP, KEEP, INCREMENT)];
            let mut bench = Bench::new(device);
            // The second rectangle has only an edge in common with the first one.
            let rectangles = [
                [(0, 0, 0), (8, 8, 0)],
                [(8, 0, 0), (16, 8, 0)],
                [(4, 4, 0), (12, 12, 0)],
                [(4, 4, 0), (12, 12, 0)],
            ];
            bench
                .draw(&commands, RECTANGLES, rectangles.as_flattened())
                .unwrap();
            for (x, y) in (0..SIDE * SIDE).map(|at| (at % SIDE, at / SIDE)) {
                let inside = |x0, y0, x1, y1| x >= x0 && x < x1 && y >= y0 && y < y1;
                let count = u32::from(inside(0, 0, 16, 8)) + 2 * u32::from(inside(4, 4, 12, 12));
                assert_eq!(bench.pixel(x, y) >> 24, OLD_ALPHA + count, "({x}, {y})");
            }
        },
    );
}

/// Two triangles with a common edge have no pixel in common.
#[test]
fn the_triangles_of_a_strip_count_only_one_time() {
    software_gpu::run(
        "pixel_tests::the_triangles_of_a_strip_count_only_one_time",
        |device| {
            let [on, test] = stencil_test(ALWAYS, 0, 0xFF);
            let commands = [on, test, operations(KEEP, KEEP, INCREMENT)];
            let strip = [
                (0, 0, 0),
                (0, 16, 0),
                (7, 0, 0),
                (9, 16, 0),
                (16, 0, 0),
                (16, 16, 0),
            ];
            let fan = [
                (5, 6, 0),
                (0, 0, 0),
                (16, 0, 0),
                (16, 16, 0),
                (0, 16, 0),
                (0, 0, 0),
            ];
            for (primitive, corners) in [(TRIANGLE_STRIP, strip), (TRIANGLE_FAN, fan)] {
                let mut bench = Bench::new(device);
                bench.draw(&commands, primitive, &corners).unwrap();
                bench.assert_pixels("one time", |_, _| (OLD_ALPHA + 1) << 24);
            }
            // Two triangles that cross without a corner in the other one.
            let star = [
                (0, 2, 0),
                (16, 2, 0),
                (8, 16, 0),
                (0, 12, 0),
                (8, 0, 0),
                (16, 12, 0),
            ];
            let mut bench = Bench::new(device);
            bench.draw(&commands, TRIANGLES, &star).unwrap();
            assert_eq!(bench.pixel(8, 8) >> 24, OLD_ALPHA + 2);
            assert_eq!(bench.pixel(1, 2) >> 24, OLD_ALPHA + 1);
        },
    );
}

/// The second draw compares with the bits in the buffer, not with all bits of the first draw.
#[test]
fn a_draw_reads_only_the_bits_of_the_format() {
    software_gpu::run(
        "pixel_tests::a_draw_reads_only_the_bits_of_the_format",
        |device| {
            for (format, reference, expected) in [(2, 0x1F, 0x11), (1, 0x9A, 0xFF), (1, 0x7F, 0)] {
                let mut bench = Bench::new(device);
                let [on, write] = stencil_test(ALWAYS, reference, 0xFF);
                let [_, read] = stencil_test(EQUAL, expected, 0xFF);
                let square = [0x0100_2000, RECTANGLES | 2];
                let first = [
                    0xD200_0000 | format,
                    on,
                    write,
                    operations(KEEP, KEEP, REPLACE),
                ];
                let second = [read, operations(KEEP, KEEP, INVERT)];
                let commands = [&first[..], &square, &second].concat();
                bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
                let bits = if format == 2 { 4 } else { 1 };
                let found = bench.pixel(0, 0) >> (32 - bits);
                assert_eq!(
                    found,
                    !expected >> (8 - bits) & ((1 << bits) - 1),
                    "{reference:#x}"
                );
            }
        },
    );
}

#[test]
fn the_write_mask_can_keep_a_part_of_a_color() {
    software_gpu::run(
        "pixel_tests::the_write_mask_can_keep_a_part_of_a_color",
        |device| {
            let clear = 0xD300_0301;
            for mask in [1, 0x0F_8001, 0xAA55_F0C3, 0x7F00_0000] {
                let commands = [
                    clear,
                    0xE800_0000 | mask & 0xFF_FFFF,
                    0xE900_0000 | mask >> 24,
                ];
                assert_eq!(
                    pixel(device, &commands),
                    OLD & mask | COLOR & !mask,
                    "{mask:#x}"
                );
            }
            // The mask has 8 bits for each color, and the format uses the high ones.
            let mut bench = Bench::new(device);
            let commands = [clear, 0xD200_0002, 0xE8C3_00F0, 0xE900_003F];
            bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
            // The colors 5, 6, 7 and 8 over 0, 1, 0 and 2 with the masks F, 0, C and 3.
            assert_eq!(bench.pixel(0, 0) & 0xFFFF, 0xA360);
            // The mask is also for the stencil value.
            let [on, test] = stencil_test(ALWAYS, 0xFF, 0xFF);
            let commands = [on, test, operations(KEEP, KEEP, REPLACE), 0xE900_00F0];
            assert_eq!(pixel(device, &commands) >> 24, 0x4F);
        },
    );
}

/// The scissor area of the second draw is larger, so the renderer reads the buffer again.
#[test]
fn a_larger_area_keeps_the_stencil_values() {
    software_gpu::run(
        "pixel_tests::a_larger_area_keeps_the_stencil_values",
        |device| {
            let mut bench = Bench::new(device);
            let [on, test] = stencil_test(ALWAYS, 0, 0xFF);
            let first = [FORMAT_8888, on, test, operations(KEEP, KEEP, INCREMENT)];
            let small = [
                scissor_end(1, 1),
                0x0100_2000,
                RECTANGLES | 2,
                scissor_end(9, 9),
            ];
            bench
                .draw(&[first, small].concat(), RECTANGLES, &SQUARE)
                .unwrap();
            assert_eq!(bench.pixel(1, 1) >> 24, OLD_ALPHA + 2);
            assert_eq!(bench.pixel(3, 3) >> 24, OLD_ALPHA + 1);
        },
    );
}

/// Shapes outside the area must not change the count of the pixels inside it.
#[test]
fn a_shape_can_go_out_of_the_drawing_area() {
    software_gpu::run(
        "pixel_tests::a_shape_can_go_out_of_the_drawing_area",
        |device| {
            let mut bench = Bench::new(device);
            let [on, test] = stencil_test(ALWAYS, 0, 0xFF);
            let area = [0xD400_0000 | 2 << 10 | 3, scissor_end(9, 12)];
            let count = [on, test, operations(KEEP, KEEP, INCREMENT)];
            let rectangles = [
                [(-500, -500, 0), (500, 500, 0)],
                [(-9, -9, 0), (-1, -1, 0)],
                [(300, 300, 0), (400, 400, 0)],
                [(20, 20, 0), (-20, -20, 0)],
                [(5, 5, 0), (500, 500, 0)],
            ];
            let commands = [&area[..], &count].concat();
            bench
                .draw(&commands, RECTANGLES, rectangles.as_flattened())
                .unwrap();
            bench.assert_pixels("five shapes", |x, y| {
                if !(3..=9).contains(&x) || !(2..=12).contains(&y) {
                    return OLD;
                }
                let count = if x >= 5 && y >= 5 { 3 } else { 2 };
                (OLD_ALPHA + count) << 24
            });
        },
    );
}

#[test]
fn the_renderer_copies_only_the_necessary_pixels() {
    software_gpu::run(
        "pixel_tests::the_renderer_copies_only_the_necessary_pixels",
        |device| {
            let copied = |commands: &[u32], corners: &[(i16, i16, u32)]| {
                let mut bench = Bench::new(device);
                bench.draw(commands, RECTANGLES, corners).unwrap();
                bench.renderer.borrow().copied_pixels()
            };
            // Two rectangles that overlap.
            let corners = [(1, 2, 0), (5, 5, 0), (3, 3, 0), (90, 90, 0)];
            let without_old_colors = [
                vec![],
                alpha_test(GREATER, 0, 0xFF).to_vec(),
                vec![0xD300_0301, 0xE8FF_0000],
            ];
            for commands in without_old_colors {
                assert_eq!(copied(&commands, &corners), 0, "{commands:x?}");
            }
            let [on, test] = stencil_test(ALWAYS, 0, 0xFF);
            let area = scissor_end(9, 8);
            let commands = [on, test, operations(KEEP, KEEP, INCREMENT), area];
            // 4 x 3 pixels, and the pixels from (3, 3) to (9, 8).
            assert_eq!(copied(&commands, &corners), 12 + 42);
            // One group with a rectangle that has no pixels in the area.
            assert_eq!(copied(&commands, &[(50, 50, 0), (60, 60, 0)]), 0);
        },
    );
}
