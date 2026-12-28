//! The CPU and a texture use the pixels on the GPU through the second range of the graphics memory.
//! See docs/hardware/graphics-memory.md#second-range

use crate::{
    bench::{Bench, OLD, RECTANGLES, SIDE, TARGET, drawn},
    software_gpu,
};
use psp_core::address::PhysAddr;

/// The second range shows the bytes from `TARGET` there, 512 of them. The translation is off.
const TARGET_IN_SECOND_RANGE: u32 = 0x0420_1600;
const RED: u32 = 0xFF00_00FF;
const BLUE: u32 = 0xFFFF_0000;

/// Draws a rectangle from the first corner to the second one. Nobody reads the pixels.
fn draw(bench: &mut Bench, color: u32, (left, top): (u32, u32), (right, bottom): (u32, u32)) {
    let corners = [color, top << 16 | left, 0, color, bottom << 16 | right, 0];
    bench.store(0x0800_2000, &corners);
    let commands = [0x0100_2000, RECTANGLES | 2];
    bench.run_without_a_reader(&commands).unwrap();
}

#[test]
fn a_read_through_a_range_gets_the_pixels_on_the_gpu() {
    software_gpu::run(
        "memory_ranges::a_read_through_a_range_gets_the_pixels_on_the_gpu",
        |device| {
            let mut bench = Bench::new(device);
            draw(&mut bench, RED, (0, 0), (SIDE, SIDE));
            let at = PhysAddr(TARGET_IN_SECOND_RANGE);
            let bytes = bench.memory.read_range(at, 512).unwrap();
            assert_eq!(*bytes, drawn(RED).to_le_bytes().repeat(128));
        },
    );
}

/// The write comes between two draws of the same kept buffer.
#[test]
fn the_next_draw_keeps_a_write_through_a_range() {
    software_gpu::run(
        "memory_ranges::the_next_draw_keeps_a_write_through_a_range",
        |device| {
            let mut bench = Bench::new(device);
            draw(&mut bench, RED, (0, 0), (SIDE, SIDE));
            let at = PhysAddr(TARGET_IN_SECOND_RANGE + 5 * 4);
            bench.memory.write_range(at, &OLD.to_le_bytes()).unwrap();
            draw(&mut bench, BLUE, (0, 0), (2, 2));
            bench.write_all();
            bench.assert_pixels("a write", |x, y| match (x, y) {
                (5, 0) => OLD,
                (0..2, 0..2) => drawn(BLUE),
                _ => drawn(RED),
            });
        },
    );
}

/// The texture is the first half of the picture, and the draw writes to a different buffer.
#[test]
fn a_texture_through_a_range_has_the_pixels_on_the_gpu() {
    software_gpu::run(
        "memory_ranges::a_texture_through_a_range_has_the_pixels_on_the_gpu",
        |device| {
            let mut bench = Bench::new(device);
            draw(&mut bench, RED, (0, 0), (SIDE, SIDE));
            draw(&mut bench, BLUE, (4, 0), (8, 8));
            bench.store_textured(&[(0, 0, (0, 0, 0)), (16, 8, (16, 8, 0))]);
            let commands = [
                0x1E00_0001,
                0xC300_0003,
                0xC200_0000,
                0xA000_0000 | TARGET_IN_SECOND_RANGE & 0xFF_FFFF,
                0xA804_0010,
                0xB800_0304,
                0xC900_0003,
                0x9C00_5000,
                0x1280_011E,
                0x0100_2000,
                RECTANGLES | 2,
            ];
            bench.run_without_a_reader(&commands).unwrap();
            let second = PhysAddr(TARGET + 0x4000);
            let pixels = bench.memory.slice(second, 512).unwrap();
            for (at, pixel) in pixels.as_chunks().0.iter().enumerate() {
                let color = if (4..8).contains(&(at % 16)) {
                    BLUE
                } else {
                    RED
                };
                let colors = u32::from_le_bytes(*pixel) & 0xFF_FFFF;
                assert_eq!(colors, color & 0xFF_FFFF, "pixel {at}");
            }
        },
    );
}
