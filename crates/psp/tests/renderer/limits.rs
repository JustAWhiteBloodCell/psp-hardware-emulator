//! Shapes exactly at the limits W and -W. See docs/hardware/graphics-engine.md#clipping
//!
//! Random positions are almost never exactly at a limit, so the comparisons with the reference do
//! not examine these rules.

use crate::{
    bench::{Bench, OLD, POINTS, SIDE, TRIANGLES},
    geometry::Vertex,
    model::{DEPTH_CLAMP, VIEWPORT, WORLD, draw, float, identity, matrix},
    software_gpu,
    transformation::large_triangle,
};
use sdl3::gpu::Device;

/// The value of each step after 1, for a number with 16 bits.
const STEP: f32 = 1.0 / 32768.0;
const WHITE: u32 = OLD | 0xFF_FFFF;

/// The viewport is a small part of the picture, so a point outside the limits could be visible.
fn is_point_drawn(device: &Device, changes: &[u32], position: [f32; 3]) -> bool {
    let sizes = [3.0, 3.0, 8192.0];
    let viewport = (VIEWPORT..).zip(sizes).map(|(at, size)| float(at, size));
    let viewport: Vec<u32> = viewport.collect();
    let vertex = Vertex {
        position,
        color: [255; 4],
        ..Vertex::default()
    };
    let mut bench = Bench::new(device);
    let commands = [&identity()[..], &viewport, changes].concat();
    draw(&mut bench, &commands, &[vertex], POINTS | 1);
    let places = (0..SIDE * SIDE).map(|at| bench.pixel(at % SIDE, at / SIDE));
    places.filter(|&pixel| pixel == WHITE).count() == 1
}

#[test]
fn a_vertex_at_a_limit_is_inside() {
    software_gpu::run("limits::a_vertex_at_a_limit_is_inside", |device| {
        for (axis, sign) in (0..3).flat_map(|axis| [(axis, 1.0), (axis, -1.0)]) {
            for clamp in [DEPTH_CLAMP & !1, DEPTH_CLAMP] {
                for (size, is_inside) in [(1.0, true), (1.0 + STEP, false)] {
                    let mut position = [0.0; 3];
                    position[axis] = size * sign;
                    let is_drawn = is_point_drawn(device, &[clamp], position);
                    assert_eq!(is_drawn, is_inside, "{position:?}, clamp {clamp:#x}");
                }
            }
        }
    });
}

/// The sum is 1 + 1 / 65536. This number has 17 bits, and the GE keeps the first 16.
/// See docs/hardware/graphics-engine.md#precision-of-the-matrices
#[test]
fn a_position_has_16_bits_at_a_limit() {
    software_gpu::run("limits::a_position_has_16_bits_at_a_limit", |device| {
        let move_right = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.5, 0.0, 0.0];
        let world = matrix(WORLD, &move_right);
        let half = 0.5 + STEP / 2.0;
        assert!(is_point_drawn(device, &world, [half, 0.0, 0.0]));
    });
}

/// The GE clips only a vertex with Z < -W.
#[test]
fn a_triangle_on_the_near_plane_is_inside() {
    software_gpu::run("limits::a_triangle_on_the_near_plane_is_inside", |device| {
        let mut bench = Bench::new(device);
        let commands = [&identity()[..], &[DEPTH_CLAMP]].concat();
        draw(&mut bench, &commands, &large_triangle(-1.0), TRIANGLES | 3);
        bench.assert_pixels("Z = -W", |_, _| WHITE);
    });
}
