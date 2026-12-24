use crate::{
    bench::{Bench, FORMAT_8888, OLD, RECTANGLES, SIDE, TARGET, drawn, scissor_end},
    software_gpu,
};
use psp_core::{address::PhysAddr, fault::Fault};

const COLOR: u32 = 0x8877_6655;
const SQUARE: [(i16, i16, u32); 2] = [(0, 0, 0), (4, 4, COLOR)];
const DRAW_AGAIN: [u32; 2] = [0x0100_2000, RECTANGLES | 2];

#[test]
fn clear_mode_writes_only_the_selected_parts() {
    software_gpu::run(
        "switches::clear_mode_writes_only_the_selected_parts",
        |device| {
            for (parts, mask) in [(0, 0), (1, 0xFF_FFFF), (2, 0xFF00_0000), (3, u32::MAX)] {
                let mut bench = Bench::new(device);
                // Clear mode ignores the texture, the tests and the blending.
                let ignored = [
                    0x1E00_0001,
                    0x2100_0001,
                    0x2200_0001,
                    0x2300_0001,
                    0x2400_0001,
                ];
                let clear = [0xD300_0001 | parts << 8];
                let commands = [&ignored[..], &clear].concat();
                bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
                let expected = COLOR & mask | OLD & !mask;
                assert_eq!(bench.pixel(3, 3), expected, "the parts {parts}");
                assert_eq!(bench.pixel(4, 4), OLD);
            }
        },
    );
}

#[test]
fn the_write_mask_keeps_a_color() {
    software_gpu::run("switches::the_write_mask_keeps_a_color", |device| {
        let clear = 0xD300_0301;
        for (color, alpha, mask) in [
            (0xFF, 0, 0xFF),
            (0xFF_FF00, 0, 0xFF_FF00),
            (0, 0xFF, 0xFF00_0000),
            (0xFF_FFFF, 0xFF, u32::MAX),
        ] {
            let mut bench = Bench::new(device);
            let commands = [clear, 0xE800_0000 | color, 0xE900_0000 | alpha];
            bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
            let expected = OLD & mask | COLOR & !mask;
            assert_eq!(bench.pixel(0, 0), expected, "the mask {mask:#x}");
        }
    });
}

#[test]
fn each_format_gets_its_color() {
    software_gpu::run("switches::each_format_gets_its_color", |device| {
        for (format, expected) in [(0, 0x732A), (1, 0xB98A), (2, 0x8765)] {
            let mut bench = Bench::new(device);
            let commands = [0xD200_0000 | format, 0xD300_0301];
            bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
            let pixels = [0, 1, 2, 3].map(|x| {
                let at = PhysAddr(TARGET + x * 2);
                u16::from_le_bytes(bench.memory.read(at).unwrap())
            });
            assert_eq!(pixels, [expected; 4], "the format {format}");
            // The next pixels are the high and the low part of an old pixel.
            assert_eq!(bench.pixel(2, 0), OLD);
        }
    });
}

/// The second draw uses the same memory, so it must see the pixels of the first one.
#[test]
fn a_different_format_or_stride_reads_the_new_pixels() {
    software_gpu::run(
        "switches::a_different_format_or_stride_reads_the_new_pixels",
        |device| {
            let mut bench = Bench::new(device);
            // The first list draws 4 x 4 pixels, and then only pixel (0, 0) with 16 bits.
            let first = [DRAW_AGAIN[0], DRAW_AGAIN[1], 0xD200_0000, scissor_end(0, 0)];
            bench.draw(&first, RECTANGLES, &SQUARE).unwrap();
            bench.draw(&[], RECTANGLES, &SQUARE).unwrap();
            let expected = drawn(COLOR) & 0xFFFF_0000 | 0x732A;
            assert_eq!(bench.pixel(0, 0), expected);
            assert_eq!(bench.pixel(1, 1), drawn(COLOR));

            let mut bench = Bench::new(device);
            let stride = 0x9D00_0000 | (SIDE / 2);
            let narrow = scissor_end(SIDE / 2 - 1, 1);
            bench
                .draw(
                    &[DRAW_AGAIN[0], DRAW_AGAIN[1], stride, narrow],
                    RECTANGLES,
                    &SQUARE,
                )
                .unwrap();
            // Line 1 with the short stride is the second half of line 0.
            for x in 0..SIDE {
                let expected = if x % 8 < 4 { drawn(COLOR) } else { OLD };
                assert_eq!(bench.pixel(x, 0), expected, "{x}");
            }
            assert_eq!(bench.pixel(0, 3), drawn(COLOR));
        },
    );
}

/// The first draw reads fewer lines than the second one.
#[test]
fn a_larger_scissor_area_keeps_the_pixels() {
    software_gpu::run(
        "switches::a_larger_scissor_area_keeps_the_pixels",
        |device| {
            let mut bench = Bench::new(device);
            let small = scissor_end(1, 1);
            let large = [0xD400_0000 | 3 << 10, scissor_end(3, 3)];
            let commands = [small, DRAW_AGAIN[0], DRAW_AGAIN[1], large[0], large[1]];
            bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
            bench.assert_pixels("two areas", |x, y| {
                let is_drawn = x < 2 && y < 2 || x < 4 && y == 3;
                if is_drawn { drawn(COLOR) } else { OLD }
            });
        },
    );
}

#[test]
fn a_state_that_we_do_not_know_is_a_fault() {
    software_gpu::run(
        "switches::a_state_that_we_do_not_know_is_a_fault",
        |device| {
            for (what, commands) in [
                ("textures", vec![0x1E00_0001]),
                ("dithering", vec![0x2000_0001]),
                ("blending", vec![0x2100_0001]),
                ("the alpha test", vec![0x2200_0001]),
                ("the depth test", vec![0x2300_0001]),
                ("the stencil test", vec![0x2400_0001]),
                ("smooth edges", vec![0x2500_0001]),
                ("the color test", vec![0x2700_0001]),
                ("logic operations", vec![0x2800_0001]),
                ("dithering", vec![0x2000_0001, 0xD300_0101]),
                ("a clear of the depth", vec![0xD300_0501]),
                ("a part of a color in the write mask", vec![0xE800_0001]),
                (
                    "a drawing area that is wider than the stride",
                    vec![scissor_end(SIDE, 0)],
                ),
            ] {
                let mut bench = Bench::new(device);
                // The vertex type needs texture coordinates when a texture is on.
                let vertex_type = if what == "textures" {
                    0x1280_011E
                } else {
                    0x1280_011C
                };
                let commands = [&[vertex_type], &commands[..]].concat();
                let result = bench.draw(&commands, RECTANGLES, &SQUARE);
                let Err(Fault::Unsupported {
                    device,
                    what: found,
                    ..
                }) = result
                else {
                    panic!("{what} gives {result:?}");
                };
                assert_eq!((device, found), ("renderer", what));
            }
            for primitive in [0x0400_0000, 0x0401_0000, 0x0402_0000] {
                let result = Bench::new(device).draw(&[], primitive, &SQUARE);
                assert!(result.is_err(), "the primitive {primitive:#x}");
            }
        },
    );
}

/// These tests always pass, so they have no effect.
#[test]
fn a_test_that_always_passes_is_not_a_fault() {
    software_gpu::run(
        "switches::a_test_that_always_passes_is_not_a_fault",
        |device| {
            let mut bench = Bench::new(device);
            let commands = [
                0x2200_0001,
                0xDB00_0001,
                0x2700_0001,
                0xD800_0001,
                FORMAT_8888,
            ];
            bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
            assert_eq!(bench.pixel(0, 0), drawn(COLOR));
        },
    );
}

#[test]
fn a_list_can_draw_in_two_buffers() {
    software_gpu::run("switches::a_list_can_draw_in_two_buffers", |device| {
        let mut bench = Bench::new(device);
        // The second buffer starts after the first one.
        let second = TARGET + SIDE * SIDE * 4;
        bench.store(second, &[OLD; 16]);
        let commands = [
            DRAW_AGAIN[0],
            DRAW_AGAIN[1],
            0x9C00_0000 | second & 0xFF_FFFF,
        ];
        bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
        for at in [TARGET, second] {
            let pixel =
                |x: u32| u32::from_le_bytes(bench.memory.read(PhysAddr(at + x * 4)).unwrap());
            assert_eq!([pixel(0), pixel(4)], [drawn(COLOR), OLD], "{at:#x}");
        }
    });
}

/// The end of the last line is after the end of the graphics memory, but nothing draws there.
#[test]
fn the_buffer_can_end_in_its_last_line() {
    software_gpu::run("switches::the_buffer_can_end_in_its_last_line", |device| {
        let mut bench = Bench::new(device);
        // Two lines, and 4 pixels of the third one.
        let start = 0x0420_0000 - (SIDE * 2 + 4) * 4;
        bench.store(start, &[OLD; (SIDE * 2 + 4) as usize]);
        let commands = [0x9C00_0000 | start & 0xFF_FFFF, scissor_end(3, 2)];
        bench.draw(&commands, RECTANGLES, &SQUARE).unwrap();
        let pixel = |x: u32, y: u32| {
            let at = PhysAddr(start + (y * SIDE + x) * 4);
            u32::from_le_bytes(bench.memory.read(at).unwrap())
        };
        assert_eq!(
            [pixel(3, 0), pixel(4, 0), pixel(3, 2)],
            [drawn(COLOR), OLD, drawn(COLOR)]
        );

        // The drawn part does not fit now.
        let result = bench.draw(&[scissor_end(4, 2)], RECTANGLES, &SQUARE);
        assert_eq!(result, Err(Fault::Unmapped(PhysAddr(start))));
    });
}
