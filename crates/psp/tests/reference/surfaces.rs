use crate::{
    commands::{Commands, IDENTITY},
    geometry::*,
};
use psp_core::graphics_engine::renderer::{Surface, SurfaceKind};

const VERTEX_TYPE: u32 = 0x12;
const LIGHTING: u32 = 0x17;
const BONE: u32 = 0x2A;
const DIVISIONS: u32 = 0x36;
const FRONT_FACE: u32 = 0x38;
const TEXTURE_MODE: u32 = 0xC0;
const TEXTURE: u32 = 3;
const COLOR: u32 = 7 << 2;
const WEIGHT: u32 = 3 << 9;

const OPEN: (u32, u32) = (3, 3);
const CLOSED: (u32, u32) = (0, 0);

fn bezier(points: (u32, u32)) -> Surface {
    Surface {
        kind: SurfaceKind::Bezier,
        points,
    }
}

fn spline(points: (u32, u32), edges: (u32, u32)) -> Surface {
    Surface {
        kind: SurfaceKind::Spline { edges },
        points,
    }
}

/// The control point with the numbers U and V.
fn points(surface: &Surface, point: impl Fn(f32, f32) -> Vertex) -> Vec<Vertex> {
    let number = |value: u32| f32::from(value as u8);
    let (u_count, v_count) = surface.points;
    let rows = (0..v_count).flat_map(|v| (0..u_count).map(move |u| (u, v)));
    rows.map(|(u, v)| point(number(u), number(v))).collect()
}

/// A flat surface: X is U and Y is V.
fn flat(u: f32, v: f32) -> Vertex {
    Vertex {
        position: [u, v, 0.0],
        ..Vertex::default()
    }
}

/// Only X changes, and only along U.
fn curve(heights: &[f32]) -> impl Fn(f32, f32) -> Vertex {
    move |u, v| Vertex {
        position: [heights[u as usize], v, 0.0],
        ..Vertex::default()
    }
}

fn divided(u: u32, v: u32) -> Commands {
    Commands::new().number(DIVISIONS, v << 8 | u)
}

fn triangles(
    surface: &Surface,
    point: impl Fn(f32, f32) -> Vertex,
    commands: &Commands,
) -> Vec<[Vertex; 3]> {
    let engine = commands.run();
    surface_triangles(surface, &points(surface, point), engine.state())
}

/// The X coordinates along U. The surface must have only one division along V.
fn first_line(triangles: &[[Vertex; 3]]) -> Vec<f32> {
    let mut line: Vec<f32> = triangles.iter().map(|t| t[0].position[0]).collect();
    // The two triangles of a square start at its first corner and at the next one.
    line.dedup();
    line
}

fn assert_close(values: &[f32], expected: &[f32]) {
    assert_eq!(values.len(), expected.len(), "{values:?}");
    for (value, expected) in values.iter().zip(expected) {
        assert!((value - expected).abs() < 1e-5, "{values:?}");
    }
}

#[test]
fn a_square_has_two_triangles() {
    let triangles = triangles(&bezier((4, 4)), flat, &divided(1, 1));
    let positions = triangles.iter().map(|t| t.map(|v| v.position));
    let [first, right, below, last] = [
        [0.0, 0.0, 0.0],
        [3.0, 0.0, 0.0],
        [0.0, 3.0, 0.0],
        [3.0, 3.0, 0.0],
    ];
    assert_eq!(
        positions.collect::<Vec<_>>(),
        [[first, below, right], [right, below, last]]
    );
}

#[test]
fn the_divisions_are_for_each_patch() {
    for (surface, divisions, expected) in [
        (bezier((4, 4)), (2, 3), 12),
        (bezier((7, 4)), (2, 3), 24),
        // The points after the last full patch have no effect.
        (bezier((6, 4)), (2, 3), 12),
        (spline((4, 4), CLOSED), (2, 3), 12),
        (spline((22, 11), OPEN), (2, 3), 19 * 8 * 12),
        // 0 operates as 1.
        (bezier((4, 4)), (0, 0), 2),
    ] {
        let triangles = triangles(&surface, flat, &divided(divisions.0, divisions.1));
        assert_eq!(triangles.len(), expected, "{surface:?} {divisions:?}");
    }
}

#[test]
fn a_bezier_curve_has_its_first_and_last_point() {
    let line = first_line(&triangles(
        &bezier((4, 4)),
        curve(&[1.0, 2.0, 4.0, 9.0]),
        &divided(2, 1),
    ));
    // (1 + 3 * 2 + 3 * 4 + 9) / 8 is in the middle.
    assert_close(&line, &[1.0, 3.5, 9.0]);
}

#[test]
fn a_spline_without_open_edges_mixes_three_points_at_its_edge() {
    let line = first_line(&triangles(
        &spline((5, 4), CLOSED),
        curve(&[6.0, 0.0, 12.0, 6.0, 30.0]),
        &divided(1, 1),
    ));
    // Each value is (a + 4 * b + c) / 6.
    assert_close(&line, &[3.0, 9.0, 11.0]);
}

#[test]
fn an_open_edge_goes_to_the_control_point() {
    let heights = [6.0, 0.0, 12.0, 6.0, 30.0];
    for (edges, expected) in [
        // With one open edge, the middle has different weights: (3 * a + 7 * b + 2 * c) / 12.
        (1, [6.0, 8.0, 11.0]),
        (2, [3.0, 8.5, 30.0]),
        (3, [6.0, 7.5, 30.0]),
    ] {
        let surface = spline((5, 4), (edges, 0));
        let line = first_line(&triangles(&surface, curve(&heights), &divided(1, 1)));
        assert_close(&line, &expected);
    }
}

#[test]
fn a_spline_with_one_patch_and_open_edges_is_a_bezier_surface() {
    let heights = [1.0, 2.0, 4.0, 9.0];
    let commands = divided(4, 1);
    let line = |surface: Surface| first_line(&triangles(&surface, curve(&heights), &commands));
    let bezier_line = line(bezier((4, 4)));
    assert_eq!(bezier_line.len(), 5);
    assert_close(&line(spline((4, 4), OPEN)), &bezier_line);
}

#[test]
fn a_surface_without_texture_coordinates_gets_one_unit_for_each_patch() {
    let triangles = triangles(&spline((5, 4), OPEN), flat, &divided(2, 1));
    let texture: Vec<_> = triangles.iter().map(|t| t[1].texture).collect();
    // The second corner is on the line V = 1.
    assert_eq!(texture[0], [0.0, 1.0]);
    assert_eq!(texture[2], [0.5, 1.0]);
    assert_eq!(texture[6], [1.5, 1.0]);
    assert_eq!(triangles[7][2].texture, [2.0, 1.0]);
}

#[test]
fn the_texture_coordinates_and_the_colors_change_as_the_position() {
    let point = |u: f32, v: f32| Vertex {
        texture: [u * 2.0, v],
        color: [(u * 40.0) as u8, 0, 0, 255],
        ..flat(u, v)
    };
    let commands = divided(2, 1).number(VERTEX_TYPE, TEXTURE | COLOR);
    let triangles = triangles(&bezier((4, 4)), point, &commands);
    // This is the vertex in the middle of the first line.
    let middle = triangles[0][2];
    assert_eq!(middle.position, [1.5, 0.0, 0.0]);
    assert_eq!(middle.texture, [3.0, 0.0]);
    assert_eq!(middle.color, [60, 0, 0, 255]);
}

#[test]
fn a_surface_without_a_color_has_the_color_of_its_first_point() {
    let point = |u: f32, v: f32| Vertex {
        color: [1, 2, 3, 4],
        ..flat(u, v)
    };
    let triangles = triangles(&bezier((4, 4)), point, &divided(1, 1));
    assert_eq!(triangles[1][2].color, [1, 2, 3, 4]);
}

#[test]
fn light_uses_the_normal_of_the_surface() {
    // The surface is in the plane X, Z. U is X, and V is Z.
    let point = |u: f32, v: f32| Vertex {
        position: [u, 0.0, v],
        normal: [1.0, 0.0, 0.0],
        ..Vertex::default()
    };
    let normal = |commands: &Commands| triangles(&bezier((4, 4)), point, commands)[0][0].normal;
    let commands = divided(1, 1);
    assert_eq!(normal(&commands), [0.0, 0.0, 1.0], "without light");
    let lit = commands.number(LIGHTING, 1);
    assert_eq!(normal(&lit), [0.0, -1.0, 0.0]);
    assert_eq!(normal(&lit.number(FRONT_FACE, 1)), [0.0, 1.0, 0.0]);
}

#[test]
fn an_environment_texture_uses_the_normal_of_the_surface_without_light() {
    let point = |u: f32, v: f32| Vertex {
        position: [u, 0.0, v],
        ..Vertex::default()
    };
    for (mode, expected) in [(0, [0.0, 0.0, 1.0]), (2, [0.0, -1.0, 0.0])] {
        let commands = divided(1, 1).number(TEXTURE_MODE, mode);
        let triangles = triangles(&bezier((4, 4)), point, &commands);
        assert_eq!(triangles[0][0].normal, expected, "mode {mode}");
    }
}

#[test]
fn the_bones_change_the_control_points() {
    let mut bone = IDENTITY;
    bone[11] = 5.0;
    let point = |u: f32, v: f32| Vertex {
        weights: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ..flat(u, v)
    };
    let commands = divided(1, 1)
        .number(VERTEX_TYPE, WEIGHT)
        .matrix(BONE, &bone);
    let vertex = triangles(&bezier((4, 4)), point, &commands)[1][2];
    assert_eq!(vertex.position, [3.0, 3.0, 5.0]);
    let clip = transform_after_bones(&vertex, commands.run().state());
    assert_eq!(clip.position, [3.0, 3.0, 5.0, 1.0]);
}

/// The triangles of a spline are in rows. A Bezier surface has one patch after the other, and V
/// changes first.
#[test]
fn the_order_of_the_triangles_depends_on_the_type() {
    let starts = |surface: Surface| {
        let triangles = triangles(&surface, flat, &divided(1, 1));
        let first = triangles.iter().step_by(2).map(|t| t[0].texture);
        first.collect::<Vec<_>>()
    };
    let [start, right, below, last] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]];
    assert_eq!(starts(spline((5, 5), CLOSED)), [start, right, below, last]);
    assert_eq!(starts(bezier((7, 7))), [start, below, right, last]);
}
