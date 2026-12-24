//! The commands 0x05 and 0x06. See docs/hardware/graphics-engine.md#curved-surfaces

use super::{
    recorder::Call,
    vertices::{INDEX_DATA, INDICES, Points, TEXTURE_ON, VERTEX_DATA, VERTICES},
    *,
};
use psp_core::graphics_engine::renderer::{Shape, Surface, SurfaceKind};

const VERTEX_ADDRESS: u32 = 0x0100_2000;
const INDEX_ADDRESS: u32 = 0x0200_3000;
const VERTEX_TYPE: u32 = 0x1200_0000;
const POSITION_8: u32 = 1 << 7;
const INDEX_8: u32 = 1 << 11;
const BEZIER: u32 = 0x0500_0000;
const SPLINE: u32 = 0x0600_0000;

fn run(kind: u32, commands: &[u32]) -> Points {
    let mut points = Points::new(&[]);
    let start = [BASE, VERTEX_ADDRESS, INDEX_ADDRESS, VERTEX_TYPE | kind];
    points
        .bench
        .run(&[&start, commands, &[END]].concat())
        .unwrap();
    points
}

/// The shapes and their number of vertices.
fn shapes(points: &Points) -> Vec<(Shape, usize)> {
    let calls = points.recorder.take().into_iter();
    calls
        .filter_map(|call| match call {
            Call::Draw {
                shape, vertices, ..
            } => Some((shape, vertices.len())),
            Call::WriteBack => None,
        })
        .collect()
}

#[test]
fn the_renderer_gets_the_control_points() {
    let bezier = Surface {
        kind: SurfaceKind::Bezier,
        points: (7, 4),
    };
    let spline = Surface {
        kind: SurfaceKind::Spline { edges: (1, 2) },
        points: (22, 11),
    };
    for (command, surface, count) in [
        (BEZIER | 4 << 8 | 7, bezier, 28),
        (SPLINE | 2 << 18 | 1 << 16 | 11 << 8 | 22, spline, 242),
    ] {
        let mut points = run(POSITION_8, &[command]);
        assert_eq!(shapes(&points), [(Shape::Surface(surface), count)]);
        assert_eq!(points.bench.read(VERTICES), VERTEX_DATA + 3 * count as u32);
    }
}

#[test]
fn a_surface_can_have_indices() {
    let mut points = run(POSITION_8 | INDEX_8, &[SPLINE | 4 << 8 | 5]);
    assert_eq!(shapes(&points)[0].1, 20);
    assert_eq!(points.bench.read(INDICES), INDEX_DATA + 20);
    assert_eq!(points.bench.read(VERTICES), VERTEX_DATA);
}

#[test]
fn a_surface_with_less_than_four_points_in_one_direction_is_not_visible() {
    for size in [0, 3 << 8 | 4, 4 << 8 | 3] {
        for command in [BEZIER, SPLINE] {
            // The vertex type is not correct, but it has no effect.
            let mut points = run(0, &[command | size]);
            assert_eq!(shapes(&points), [], "{size:#x}");
            assert_eq!(points.bench.read(VERTICES), VERTEX_DATA);
        }
    }
}

/// The GE makes the coordinates.
#[test]
fn a_surface_does_not_need_texture_coordinates() {
    let points = run(POSITION_8, &[TEXTURE_ON, BEZIER | 4 << 8 | 4]);
    assert_eq!(shapes(&points).len(), 1);
}
