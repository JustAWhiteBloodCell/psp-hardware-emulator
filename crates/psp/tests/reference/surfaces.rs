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
    assert_eq!(line, [1.0, 3.5, 9.0]);
}

#[test]
fn a_spline_without_open_edges_mixes_three_points_at_its_edge() {
    let line = first_line(&triangles(
        &spline((5, 4), CLOSED),
        curve(&[6.0, 0.0, 12.0, 6.0, 30.0]),
        &divided(1, 1),
    ));
    // Without rounding, each value is (a + 4 * b + c) / 6: 3, 9 and 11. The GE uses 85/256 and
    // 171/256 for 1/3 and 2/3.
    assert_eq!(line, [765.0, 2307.0, 2811.0].map(|height| height / 256.0));
}

#[test]
fn an_open_edge_goes_to_the_control_point() {
    let heights = [6.0, 0.0, 12.0, 6.0, 30.0];
    for (edges, expected) in [
        // Without rounding, the middle is (3 * a + 7 * b + 2 * c) / 12: 8 for the first edge and
        // 8.5 for the last one.
        (1, [6.0, 2049.0 / 256.0, 2811.0 / 256.0]),
        (2, [765.0 / 256.0, 2178.0 / 256.0, 30.0]),
        (3, [6.0, 7.5, 30.0]),
    ] {
        let surface = spline((5, 4), (edges, 0));
        let line = first_line(&triangles(&surface, curve(&heights), &divided(1, 1)));
        assert_eq!(line, expected);
    }
}

#[test]
fn a_spline_with_one_patch_and_open_edges_is_a_bezier_surface() {
    let heights = [1.0, 2.0, 4.0, 9.0];
    let commands = divided(4, 1);
    let line = |surface: Surface| first_line(&triangles(&surface, curve(&heights), &commands));
    let bezier_line = line(bezier((4, 4)));
    assert_eq!(bezier_line.len(), 5);
    assert_eq!(line(spline((4, 4), OPEN)), bezier_line);
}

/// 1/3 is 85/256, and 2/3 is 1 - 85/256.
#[test]
fn a_location_is_a_multiple_of_1_256_of_a_patch() {
    let triangles = triangles(&bezier((7, 4)), flat, &divided(3, 1));
    let along_u = triangles.iter().step_by(2).map(|t| t[0].texture[0]);
    let expected = [0.0, 85.0, 171.0, 256.0, 341.0, 427.0].map(|part| part / 256.0);
    assert_eq!(along_u.collect::<Vec<_>>(), expected);
}

#[test]
fn a_point_between_two_points_has_16_bits() {
    let middle = |height: f32| {
        let surface = bezier((4, 4));
        let line = first_line(&triangles(&surface, curve(&[height; 4]), &divided(2, 1)));
        // The first and the last point do not change.
        assert_eq!([line[0], *line.last().unwrap()], [height; 2]);
        *line.get(1).unwrap()
    };
    let small = 1.0 / 65536.0;
    assert_eq!(middle(1.0 + small), 1.0);
    assert_eq!(middle(-1.0 - small), -1.0);
}

/// Each step of a spline also has this exception, not only a Bezier patch.
#[test]
fn a_spline_keeps_all_bits_at_an_open_edge() {
    let height = 1.0 + 1.0 / 65536.0;
    let surface = spline((5, 4), (3, 3));
    let line = first_line(&triangles(&surface, curve(&[height; 5]), &divided(2, 1)));
    assert_eq!([line[0], *line.last().unwrap()], [height; 2]);
    assert_eq!(line[1], 1.0);
}

/// A part of a difference goes to the next smaller number, also below 0.
#[test]
fn the_sign_of_a_height_changes_its_rounding() {
    let line = |last: f32| {
        let heights = [0.0, 0.0, 0.0, last];
        first_line(&triangles(&bezier((4, 4)), curve(&heights), &divided(3, 1)))
    };
    let parts = |numbers: [f32; 4]| numbers.map(|number| number / 2_097_152.0);
    assert_eq!(line(1.0), parts([0.0, 76764.0, 625024.0, 2097152.0]));
    assert_eq!(line(-1.0), parts([0.0, -76768.0, -625040.0, -2097152.0]));
}

#[test]
fn a_color_has_15_bits_between_two_points() {
    let point = |u: f32, v: f32| {
        let [first, last] = [0.0, 3.0].map(|end| {
            if u.to_bits() == f32::to_bits(end) {
                203
            } else {
                0
            }
        });
        Vertex {
            color: [last, 7, 255, first],
            ..flat(u, v)
        }
    };
    let commands = divided(2, 1).number(VERTEX_TYPE, COLOR);
    let triangles = triangles(&bezier((4, 4)), point, &commands);
    // 203/8 is 25.375. The low 7 bits of each color are 1, so the GE rounds up here.
    assert_eq!(triangles[0][2].color, [26, 7, 255, 26]);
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

fn lines(surface: &Surface, commands: &Commands) -> Vec<[[f32; 2]; 2]> {
    let engine = commands.run();
    let lines = surface_lines(surface, &points(surface, flat), engine.state());
    lines.iter().map(|ends| ends.map(|v| v.texture)).collect()
}

#[test]
fn only_the_last_division_of_a_patch_has_a_line_on_its_right_side() {
    let [start, middle, right] = [[0.0, 0.0], [0.5, 0.0], [1.0, 0.0]];
    let [below, middle_below, end] = [[0.0, 1.0], [0.5, 1.0], [1.0, 1.0]];
    assert_eq!(
        lines(&bezier((4, 4)), &divided(2, 1)),
        [
            [start, below],
            [below, middle],
            [middle, middle_below],
            [middle_below, right],
            [right, end],
        ]
    );
}

/// The side between two patches is a line of each one, also for a spline.
#[test]
fn two_patches_have_the_same_line_between_them() {
    let side = [[1.0, 0.0], [1.0, 1.0]];
    for surface in [bezier((7, 4)), spline((5, 4), OPEN)] {
        let lines = lines(&surface, &divided(3, 1));
        assert_eq!(lines.len(), 2 * 7, "{surface:?}");
        let sides = lines.iter().filter(|line| **line == side);
        assert_eq!(sides.count(), 2, "{surface:?}");
    }
}

#[test]
fn a_surface_has_a_point_for_each_vertex() {
    for (surface, expected) in [
        (bezier((4, 4)), 5 * 4),
        // Each patch of a Bezier surface has its own vertices.
        (bezier((7, 4)), 2 * 5 * 4),
        (spline((5, 4), OPEN), 9 * 4),
    ] {
        let engine = divided(4, 3).run();
        let points = surface_points(&surface, &points(&surface, flat), engine.state());
        assert_eq!(points.len(), expected, "{surface:?}");
    }
}
