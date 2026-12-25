//! The rules are in docs/hardware/graphics-engine.md#smooth-lines.

use crate::{
    bench::{Bench, LINES, OLD, POINTS, RECTANGLES, SIDE, TARGET, TRIANGLES},
    diamond::{Point, alpha, has_pixel},
    lines::vertex,
    model::{Random, THROUGH_TYPE, draw},
    software_gpu,
};
use psp_core::fault::Fault;

pub const SMOOTH_LINES: u32 = 0x2500_0001;
const TEXTURE_ON: u32 = 0x1E00_0001;
/// The result is the new color * the new alpha. The old color has no effect.
pub const SHOW_ALPHA: [u32; 3] = [0x2100_0001, 0xDF00_00A2, 0xE100_0000];
const VERTEX_ALPHA: u32 = 200;

/// The red of a pixel with red 255 and this alpha.
fn shown(alpha: u32) -> u32 {
    let red = 511 * (2 * alpha + 1) / 1024;
    OLD & 0xFF00_0000 | red
}

fn commands() -> Vec<u32> {
    [&[THROUGH_TYPE, SMOOTH_LINES], &SHOW_ALPHA[..]].concat()
}

fn corners(points: &[Point]) -> Vec<crate::geometry::Vertex> {
    let corner = |&point: &Point| {
        let mut corner = vertex(point, 0.0, 255);
        corner.color[3] = VERTEX_ALPHA as u8;
        corner
    };
    points.iter().map(corner).collect()
}

#[test]
fn the_distance_to_a_smooth_line_is_its_alpha() {
    software_gpu::run(
        "smooth_lines::the_distance_to_a_smooth_line_is_its_alpha",
        |device| {
            let mut bench = Bench::new(device);
            let mut random = Random(1);
            for seed in 0..600 {
                let size = [48, 256, 6000][seed % 3];
                let mut point =
                    || [(); 2].map(|()| i64::from(random.below(size)) + 128 - i64::from(size) / 2);
                let ends = [point(), point()];
                bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                draw(&mut bench, &commands(), &corners(&ends), LINES | 2);
                bench.assert_pixels(&format!("{ends:?}"), |x, y| {
                    if has_pixel(ends, x, y) {
                        shown(alpha(ends, x, y))
                    } else {
                        OLD
                    }
                });
            }
        },
    );
}

#[test]
fn clear_mode_has_no_smooth_lines() {
    software_gpu::run("smooth_lines::clear_mode_has_no_smooth_lines", |device| {
        let mut bench = Bench::new(device);
        let commands = [THROUGH_TYPE, SMOOTH_LINES, 0xD300_0301];
        let corners = corners(&[[16, 16], [80, 16]]);
        draw(&mut bench, &commands, &corners, LINES | 2);
        assert_eq!(bench.pixel(2, 1), VERTEX_ALPHA << 24 | 255);
    });
}

fn assert_fault(result: &Result<(), Fault>, expected: &str) {
    let is_correct = matches!(
        result,
        Err(Fault::Unsupported { what, .. }) if *what == expected
    );
    assert!(is_correct, "{expected}: {result:?}");
}

/// No source tells what the switch does with them.
#[test]
fn other_smooth_shapes_are_a_fault() {
    software_gpu::run("smooth_lines::other_smooth_shapes_are_a_fault", |device| {
        for primitive in [POINTS, TRIANGLES, RECTANGLES] {
            let mut bench = Bench::new(device);
            let corners = [
                (1, 1, 0),
                (5, 1, 0),
                (1, 5, 0),
                (5, 5, 0),
                (1, 1, 0),
                (5, 1, 0),
            ];
            let result = bench.draw(&[SMOOTH_LINES], primitive, &corners);
            assert_fault(&result, "smooth edges of a shape that is not a line");
        }
        let mut bench = Bench::new(device);
        // A surface with 4 x 4 points.
        let surface = [SMOOTH_LINES, 0x1200_019F, 0x0100_2000, 0x0500_0404];
        let result = bench.run(&surface);
        assert_fault(&result, "smooth edges of a shape that is not a line");
    });
}

#[test]
fn a_smooth_line_with_a_texture_is_a_fault() {
    software_gpu::run(
        "smooth_lines::a_smooth_line_with_a_texture_is_a_fault",
        |device| {
            let mut bench = Bench::new(device);
            let corners = [(0, 0, (1, 1, 0)), (4, 0, (5, 1, 0))];
            let result = bench.draw_textured(&[TEXTURE_ON, SMOOTH_LINES], LINES, &corners);
            assert_fault(&result, "a smooth line with a texture");
        },
    );
}
