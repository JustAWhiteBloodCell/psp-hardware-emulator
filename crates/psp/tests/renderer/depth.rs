use crate::{
    bench::{Bench, DeepCorner, OLD, RECTANGLES, SIDE, SMOOTH, TRIANGLES, drawn, scissor_end},
    software_gpu,
};
use psp_core::{address::PhysAddr, fault::Fault};
use sdl3::gpu::Device;

const DEPTHS: u32 = 0x0400_8000;
const ADDRESS: u32 = 0x9E00_8000;
const STRIDE: u32 = 0x9F00_0000;
const CLEAR_DEPTH: u32 = 0xD300_0401;
const TEST_ON: u32 = 0x2300_0001;
const COMPARISON: u32 = 0xDE00_0000;
const ALWAYS: u32 = 1;
const NO_WRITES: u32 = 0xE700_0001;
const COLOR: u32 = 0xFF66_5544;
/// The depth of each pixel before a test.
const OLD_DEPTH: u16 = 1000;

fn bench(device: &Device) -> Bench {
    let mut bench = Bench::new(device);
    let pair = u32::from(OLD_DEPTH) << 16 | u32::from(OLD_DEPTH);
    bench.store(DEPTHS, &[pair; (SIDE * SIDE / 2) as usize]);
    bench.run(&[ADDRESS, STRIDE | SIDE]).unwrap();
    bench
}

fn square(depth: u16) -> [DeepCorner; 2] {
    // The rectangle has the depth of the second corner.
    [((0, 0, 0), 7), ((4, 4, COLOR), depth)]
}

fn depth(bench: &Bench, at: u32) -> u16 {
    u16::from_le_bytes(bench.memory.read(PhysAddr(DEPTHS + at * 2)).unwrap())
}

fn assert_depths(bench: &Bench, name: &str, expected: impl Fn(u32, u32) -> u16) {
    for (x, y) in (0..SIDE * SIDE).map(|at| (at % SIDE, at / SIDE)) {
        assert_eq!(
            depth(bench, y * SIDE + x),
            expected(x, y),
            "{name}: ({x}, {y})"
        );
    }
}

#[test]
fn a_clear_of_the_depth_keeps_the_colors() {
    software_gpu::run("depth::a_clear_of_the_depth_keeps_the_colors", |device| {
        for new in [0, 1, 0x7FFF, 0x8000, 0xFFFE, 0xFFFF] {
            let mut bench = bench(device);
            bench
                .draw_deep(&[CLEAR_DEPTH], RECTANGLES, &square(new))
                .unwrap();
            assert_depths(&bench, &format!("{new:#x}"), |x, y| {
                if x < 4 && y < 4 { new } else { OLD_DEPTH }
            });
            bench.assert_pixels("the colors", |_, _| OLD);
        }
    });
}

/// The new depth is on the left side of the comparison.
#[test]
fn the_depth_test_compares_the_new_depth_with_the_old_one() {
    software_gpu::run(
        "depth::the_depth_test_compares_the_new_depth_with_the_old_one",
        |device| {
            // Passes for a smaller, an equal and a larger new depth.
            let comparisons = [
                [false, false, false],
                [true, true, true],
                [false, true, false],
                [true, false, true],
                [true, false, false],
                [true, true, false],
                [false, false, true],
                [false, true, true],
            ];
            for (comparison, passes) in comparisons.into_iter().enumerate() {
                for (new, passes) in (OLD_DEPTH - 1..).zip(passes) {
                    let mut bench = bench(device);
                    let commands = [TEST_ON, COMPARISON | comparison as u32];
                    bench
                        .draw_deep(&commands, RECTANGLES, &square(new))
                        .unwrap();
                    let expected = if passes {
                        (drawn(COLOR), new)
                    } else {
                        (OLD, OLD_DEPTH)
                    };
                    let found = (bench.pixel(3, 3), depth(&bench, 3 * SIDE + 3));
                    assert_eq!(found, expected, "comparison {comparison} with {new}");
                }
            }
        },
    );
}

#[test]
fn a_draw_can_keep_the_depth() {
    software_gpu::run("depth::a_draw_can_keep_the_depth", |device| {
        for commands in [&[TEST_ON, COMPARISON | ALWAYS, NO_WRITES][..], &[]] {
            let mut bench = bench(device);
            bench.draw_deep(commands, RECTANGLES, &square(5)).unwrap();
            assert_eq!(bench.pixel(0, 0), drawn(COLOR));
            assert_depths(&bench, &format!("{commands:x?}"), |_, _| OLD_DEPTH);
        }
        // The switch for the writes has no effect in clear mode.
        let mut bench = bench(device);
        bench
            .draw_deep(&[NO_WRITES, CLEAR_DEPTH], RECTANGLES, &square(5))
            .unwrap();
        assert_eq!(depth(&bench, 0), 5);
    });
}

/// The write mask is only for the color buffer.
#[test]
fn a_draw_can_change_only_the_depth() {
    software_gpu::run("depth::a_draw_can_change_only_the_depth", |device| {
        let mut bench = bench(device);
        let commands = [TEST_ON, COMPARISON | ALWAYS, 0xE8FF_FFFF];
        bench.draw_deep(&commands, RECTANGLES, &square(5)).unwrap();
        assert_eq!((bench.pixel(0, 0), depth(&bench, 0)), (OLD, 5));
    });
}

/// The tolerance is 1, because the host can round the depth between two vertices up or down.
#[test]
fn a_triangle_has_the_depth_between_its_corners() {
    software_gpu::run(
        "depth::a_triangle_has_the_depth_between_its_corners",
        |device| {
            let mut bench = bench(device);
            let corners = [((0, 0, 0), 0), ((16, 0, 0), 16000), ((0, 16, 0), 48000)];
            let commands = [TEST_ON, COMPARISON | ALWAYS, SMOOTH];
            bench.draw_deep(&commands, TRIANGLES, &corners).unwrap();
            for (x, y) in [(0, 0), (5, 2), (7, 7), (14, 0), (0, 14)] {
                let expected = (2 * x + 1) * 500 + (2 * y + 1) * 1500;
                let found = u32::from(depth(&bench, y * SIDE + x));
                assert!(
                    found.abs_diff(expected) <= 1,
                    "({x}, {y}): {found}, not {expected}"
                );
            }
            assert_eq!(depth(&bench, 15 * SIDE + 15), OLD_DEPTH);
        },
    );
}

#[test]
fn the_draws_of_a_list_see_the_depth_of_the_earlier_ones() {
    software_gpu::run(
        "depth::the_draws_of_a_list_see_the_depth_of_the_earlier_ones",
        |device| {
            let mut bench = bench(device);
            let less = COMPARISON | 4;
            // The first draw has no depth, the second one reads it, and the third one needs more lines.
            let draw = [0x0100_2000, RECTANGLES | 2];
            let commands = [
                &draw[..],
                &[TEST_ON, less, scissor_end(1, 1)],
                &draw,
                &[scissor_end(3, 3)],
            ];
            bench
                .draw_deep(&commands.concat(), RECTANGLES, &square(5))
                .unwrap();
            assert_depths(&bench, "three draws", |x, y| {
                if x < 4 && y < 4 { 5 } else { OLD_DEPTH }
            });
            // The same depth is not less.
            let other = [((0, 0, 0), 5), ((4, 4, 0), 5)];
            bench.draw_deep(&[], RECTANGLES, &other).unwrap();
            assert_eq!(bench.pixel(0, 0), drawn(COLOR));
        },
    );
}

#[test]
fn a_list_can_use_two_depth_buffers() {
    software_gpu::run("depth::a_list_can_use_two_depth_buffers", |device| {
        let mut bench = bench(device);
        let draw = [0x0100_2000, RECTANGLES | 2];
        // The second buffer starts at line 8 of the first one.
        let second = ADDRESS + 8 * SIDE * 2;
        let commands = [&[CLEAR_DEPTH], &draw[..], &[second]].concat();
        bench.draw_deep(&commands, RECTANGLES, &square(5)).unwrap();
        assert_depths(&bench, "two buffers", |x, y| {
            if x < 4 && y % 8 < 4 { 5 } else { OLD_DEPTH }
        });
    });
}

#[test]
fn the_depth_buffer_can_have_a_different_stride() {
    software_gpu::run(
        "depth::the_depth_buffer_can_have_a_different_stride",
        |device| {
            for stride in [8, 32] {
                let mut bench = bench(device);
                let commands = [STRIDE | stride, scissor_end(7, 3), CLEAR_DEPTH];
                bench.draw_deep(&commands, RECTANGLES, &square(5)).unwrap();
                for at in 0..stride * 4 {
                    let expected = if at % stride < 4 { 5 } else { OLD_DEPTH };
                    assert_eq!(depth(&bench, at), expected, "{stride}: {at}");
                }
            }
            let mut bench = bench(device);
            let commands = [STRIDE | 8, scissor_end(8, 3), CLEAR_DEPTH];
            let result = bench.draw_deep(&commands, RECTANGLES, &square(5));
            let fault = Fault::Unsupported {
                device: "renderer",
                what: "a drawing area that is wider than the stride of the depth buffer",
                value: 8,
            };
            assert_eq!(result, Err(fault));
        },
    );
}

/// The graphics memory can end after the drawn part of the last line.
#[test]
fn the_depth_buffer_can_end_in_its_last_line() {
    software_gpu::run(
        "depth::the_depth_buffer_can_end_in_its_last_line",
        |device| {
            let mut bench = bench(device);
            let start = 0x0420_0000 - (SIDE * 3 + 8) * 2;
            let commands = [
                0x9E00_0000 | start & 0xFF_FFFF,
                scissor_end(7, 3),
                CLEAR_DEPTH,
            ];
            bench.draw_deep(&commands, RECTANGLES, &square(5)).unwrap();
            let last = PhysAddr(start + (SIDE * 3 + 3) * 2);
            assert_eq!(bench.memory.read(last), Ok(5_u16.to_le_bytes()));
        },
    );
}

/// The first draw of the VSH of 1.50 has these values. Its two buffers have the same address.
#[test]
fn the_stride_has_no_effect_on_one_line() {
    software_gpu::run("depth::the_stride_has_no_effect_on_one_line", |device| {
        let one_pixel = [
            0x9C00_0000, // the color buffer
            0x9D04_0000 | 480,
            0xD200_0000, // RGB565
            0x9E00_0000, // the depth buffer
            0x9F04_0000,
            0x1600_0000, // the end of the region
            scissor_end(0, 0),
            0xD300_0701, // clear mode with color, alpha and depth
        ];
        let blending_and_texture = [&one_pixel[..], &[0x2100_0001, 0x1E00_0001]].concat();
        for commands in [&one_pixel[..], &blending_and_texture] {
            let mut bench = bench(device);
            let buffers = 0x0400_0000;
            bench.store(buffers, &[OLD; 2]);
            let corners = [((0, 0, 0), 0), ((1, 1, COLOR), 0x1234)];
            bench.draw_deep(commands, RECTANGLES, &corners).unwrap();
            // The renderer writes the depth after the color.
            let word = |at| u32::from_le_bytes(bench.memory.read(PhysAddr(at)).unwrap());
            let first = OLD & 0xFFFF_0000 | 0x1234;
            assert_eq!([word(buffers), word(buffers + 4)], [first, OLD]);
        }
    });
}
