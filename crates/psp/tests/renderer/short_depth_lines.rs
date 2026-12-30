//! The drawing area ends after the stride of the depth buffer. All scenes are invented.
//! See docs/hardware/graphics-engine.md#short-lines-of-depths

use crate::{
    bench::{Bench, DeepCorner, OLD, RECTANGLES, SIDE, TARGET, drawn, scissor_end},
    software_gpu,
};
use psp_core::{address::PhysAddr, fault::Fault};
use sdl3::gpu::Device;

const DEPTHS: u32 = 0x0400_8000;
const DEPTH_ADDRESS: u32 = 0x9E00_0000;
const STRIDE: u32 = 4;
const SHORT_LINES: u32 = 0x9F00_0000 | STRIDE;
const SCISSOR_START: u32 = 0xD400_0000;
const CLEAR_DEPTHS: u32 = 0xD300_0401;
const CLEAR_ALL: u32 = 0xD300_0701;
const NO_CLEAR: u32 = 0xD300_0000;
const TEST_ON: u32 = 0x2300_0001;
const GREATER: u32 = 0xDE00_0006;
const OLD_WORD: u32 = 0x1111_2222;
const COLOR: u32 = 0x66_5544;
/// The area has 4 x 8 pixels, from (10, 8) to (13, 15).
const FIRST: (u32, u32) = (10, 8);
const LAST: (u32, u32) = (13, 15);

fn bench(device: &Device, depths: u32) -> Bench {
    let mut bench = Bench::new(device);
    bench.store(DEPTHS, &[OLD_WORD; 256]);
    let depths = DEPTH_ADDRESS | depths & 0xFF_FFFF;
    bench.run(&[depths, SHORT_LINES]).unwrap();
    bench
}

fn scissor(first: (u32, u32), last: (u32, u32)) -> [u32; 2] {
    let start = SCISSOR_START | first.1 << 10 | first.0;
    [start, scissor_end(last.0, last.1)]
}

fn is_in_area(x: u32, y: u32) -> bool {
    (FIRST.0..=LAST.0).contains(&x) && (FIRST.1..=LAST.1).contains(&y)
}

/// The second corner gives the color and the depth.
fn rectangle(start: (i16, i16), end: (i16, i16), color: u32, depth: u16) -> [DeepCorner; 2] {
    [((start.0, start.1, 7), 9), ((end.0, end.1, color), depth)]
}

fn full(color: u32, depth: u16) -> [DeepCorner; 2] {
    rectangle((0, 0), (16, 16), color, depth)
}

/// The place of each depth of the area, in depths from the start of the buffer.
fn places() -> impl Iterator<Item = (u32, u32)> {
    (FIRST.1..=LAST.1).flat_map(|y| (FIRST.0..=LAST.0).map(move |x| (x, y * STRIDE + x)))
}

#[test]
fn a_clear_and_a_test_use_the_depth_of_each_pixel() {
    software_gpu::run(
        "short_depth_lines::a_clear_and_a_test_use_the_depth_of_each_pixel",
        |device| {
            let mut bench = bench(device, DEPTHS);
            let clear = [&scissor(FIRST, LAST)[..], &[CLEAR_DEPTHS]].concat();
            bench.draw_deep(&clear, RECTANGLES, &full(0, 100)).unwrap();
            let test = [NO_CLEAR, TEST_ON, GREATER];
            for (start, end, depth) in [((0, 0), (12, 16), 50), ((12, 0), (16, 16), 200)] {
                let corners = rectangle(start, end, COLOR, depth);
                bench.draw_deep(&test, RECTANGLES, &corners).unwrap();
            }
            bench.assert_pixels("the colors", |x, y| {
                if is_in_area(x, y) && x >= 12 {
                    drawn(COLOR)
                } else {
                    OLD
                }
            });
            for at in 0..SIDE * STRIDE + SIDE {
                let old = [0x2222, 0x1111][at as usize % 2];
                let expected = places()
                    .find(|&(_, place)| place == at)
                    .map_or(old, |(x, _)| if x < 12 { 100 } else { 200 });
                let address = PhysAddr(DEPTHS + at * 2);
                let depth = u16::from_le_bytes(bench.memory.read(address).unwrap());
                assert_eq!(depth, expected, "{at}");
            }
        },
    );
}

/// The colors and the depths have the same start, and an earlier draw is only on the GPU.
#[test]
fn the_depths_can_be_in_the_same_picture() {
    software_gpu::run(
        "short_depth_lines::the_depths_can_be_in_the_same_picture",
        |device| {
            let mut bench = bench(device, TARGET);
            bench
                .draw_deep(&[], RECTANGLES, &full(0x33_2211, 0))
                .unwrap();
            let clear = [&scissor(FIRST, LAST)[..], &[CLEAR_DEPTHS]].concat();
            bench
                .draw_deep(&clear, RECTANGLES, &full(0, 0x0101))
                .unwrap();
            let test = [NO_CLEAR, TEST_ON, GREATER];
            bench
                .draw_deep(&test, RECTANGLES, &full(COLOR, 0x0202))
                .unwrap();
            // The 32 depths start at place 42, and two of them are in one pixel.
            bench.assert_pixels("the picture", |x, y| match y * SIDE + x {
                21..37 => 0x0202_0202,
                _ if is_in_area(x, y) => drawn(COLOR),
                _ => drawn(0x33_2211),
            });
        },
    );
}

#[test]
fn a_draw_with_an_effect_of_the_sequence_is_a_fault() {
    software_gpu::run(
        "short_depth_lines::a_draw_with_an_effect_of_the_sequence_is_a_fault",
        |device| {
            let fault = Err(Fault::Unsupported {
                device: "renderer",
                what: "a drawing area that is wider than the stride of the depth buffer",
                value: STRIDE,
            });
            let cases = [
                (
                    "two pixels have one depth",
                    DEPTHS,
                    (9, 8),
                    CLEAR_DEPTHS,
                    fault,
                ),
                (
                    "a color is in the depths",
                    TARGET,
                    (10, 0),
                    CLEAR_ALL,
                    fault,
                ),
                ("only depths", TARGET, (10, 0), CLEAR_DEPTHS, Ok(())),
            ];
            for (name, depths, first, clear, expected) in cases {
                let mut bench = bench(device, depths);
                let commands = [&scissor(first, LAST)[..], &[clear]].concat();
                let result = bench.draw_deep(&commands, RECTANGLES, &full(0, 0));
                assert_eq!(result, expected, "{name}");
            }
        },
    );
}
