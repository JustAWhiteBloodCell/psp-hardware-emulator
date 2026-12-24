use crate::{
    commands::{Commands, VIEWPORT_CENTER},
    geometry::*,
};

const DEPTH_CLAMP: u32 = 0x1C;
const SMOOTH: u32 = 0x50;
/// The first number after 1 that the GE has. A vertex with it and a W of 1 is outside the limit.
const LIMIT: f32 = 1.0 + 1.0 / 32768.0;

const NOTHING: [[ClipVertex; 3]; 0] = [];

fn vertex(position: [f32; 4], red: f32) -> ClipVertex {
    ClipVertex {
        position,
        color: [red, 0.0, 0.0, 255.0],
        ..ClipVertex::default()
    }
}

/// W is 1. X and Y are different for each vertex.
fn triangle(depths: [f32; 3]) -> [ClipVertex; 3] {
    [
        vertex([0.0, 0.0, depths[0], 1.0], 0.0),
        vertex([8.0, 0.0, depths[1], 1.0], 100.0),
        vertex([0.0, 8.0, depths[2], 1.0], 200.0),
    ]
}

/// The point 0 is in the center of the screen coordinates.
fn commands() -> Commands {
    Commands::new()
        .floats(VIEWPORT_CENTER, &[2048.0, 2048.0, 32768.0])
        .number(SMOOTH, 1)
}

fn with_clamp() -> Commands {
    commands().number(DEPTH_CLAMP, 1)
}

fn positions(triangles: &[[ClipVertex; 3]]) -> Vec<[[f32; 4]; 3]> {
    let triangles = triangles.iter();
    triangles
        .map(|corners| corners.map(|v| v.position))
        .collect()
}

#[test]
fn a_triangle_inside_the_limits_does_not_change() {
    let triangle = triangle([-1.0, 0.0, 1.0]);
    for commands in [commands(), with_clamp()] {
        assert_eq!(clip(&triangle, commands.run().state()), [triangle]);
    }
}

#[test]
fn a_vertex_before_the_near_plane_makes_two_triangles() {
    let triangles = clip(&triangle([-3.0, 1.0, 1.0]), with_clamp().run().state());
    let [near_1, near_2] = [[4.0, 0.0, -1.0, 1.0], [0.0, 4.0, -1.0, 1.0]];
    let [far_1, far_2] = [[8.0, 0.0, 1.0, 1.0], [0.0, 8.0, 1.0, 1.0]];
    assert_eq!(
        positions(&triangles),
        [[near_1, far_1, far_2], [near_1, far_2, near_2]]
    );
    assert_eq!(triangles[0].map(|v| v.color[0]), [50.0, 100.0, 200.0]);
    assert_eq!(triangles[1].map(|v| v.color[0]), [50.0, 200.0, 100.0]);
}

#[test]
fn without_the_clamp_a_triangle_is_not_clipped() {
    let triangle = triangle([-3.0, 1.0, 1.0]);
    assert_eq!(clip(&triangle, commands().run().state()), [triangle]);
}

#[test]
fn without_the_clamp_each_vertex_must_be_before_the_camera() {
    for (w, is_visible) in [(1.0, true), (0.0, false), (-1.0, false)] {
        let mut triangle = triangle([0.0; 3]);
        triangle[1].position = [0.0, 0.0, 0.5, w];
        let triangles = clip(&triangle, commands().run().state());
        assert_eq!(!triangles.is_empty(), is_visible, "W {w}");
    }
}

#[test]
fn a_rectangle_needs_two_vertices_before_the_camera() {
    for (w, is_visible) in [(1.0, true), (-1.0, false)] {
        let corners = [[0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.5, w]];
        let corners = corners.map(|position| vertex(position, 0.0));
        for commands in [commands(), with_clamp()] {
            let is_drawn = is_rectangle_visible(&corners, commands.run().state());
            assert_eq!(is_drawn, is_visible, "W {w}");
        }
    }
}

/// The GE does not clip this vertex, so its position on the screen is important.
#[test]
fn a_vertex_on_the_near_plane_must_be_on_the_screen() {
    let mut triangle = triangle([-1.0, 1.0, 1.0]);
    let engine = with_clamp().run();
    assert_eq!(clip(&triangle, engine.state()).len(), 1);
    triangle[0].position[0] = -4000.0;
    assert_eq!(clip(&triangle, engine.state()), NOTHING);
}

#[test]
fn a_new_vertex_has_a_part_of_all_values() {
    let mut triangle = triangle([-3.0, 1.0, 1.0]);
    triangle[1].second_color = [2.0, 4.0, 6.0];
    triangle[1].texture = [1.0, 2.0, 4.0];
    triangle[1].fog = 0.5;
    let new = clip(&triangle, with_clamp().run().state())[0][0];
    assert_eq!(new.second_color, [1.0, 2.0, 3.0]);
    assert_eq!(new.texture, [0.5, 1.0, 2.0]);
    assert_eq!(new.fog, 0.25);
}

#[test]
fn two_vertices_before_the_near_plane_make_one_triangle() {
    let triangles = clip(&triangle([1.0, -3.0, -3.0]), with_clamp().run().state());
    let expected = [
        [0.0, 0.0, 1.0, 1.0],
        [4.0, 0.0, -1.0, 1.0],
        [0.0, 4.0, -1.0, 1.0],
    ];
    assert_eq!(positions(&triangles), [expected]);
}

#[test]
fn a_vertex_behind_the_camera_is_clipped() {
    let mut triangle = triangle([1.0, 1.0, 1.0]);
    // Z + W is -2, and Z / W is 0.
    triangle[0].position = [0.0, 0.0, 0.0, -2.0];
    let triangles = clip(&triangle, with_clamp().run().state());
    let near = [4.0, 0.0, 0.5, -0.5];
    assert_eq!(triangles.len(), 2);
    assert_eq!(triangles[0][0].position, near);
}

#[test]
fn flat_shading_uses_the_last_vertex_of_the_first_triangle() {
    let engine = with_clamp().number(SMOOTH, 0).run();
    for triangle in clip(&triangle([-3.0, 1.0, 1.0]), engine.state()) {
        assert_eq!(triangle.map(|v| v.color[0]), [200.0; 3]);
    }
    let [whole] = clip(&triangle([0.0; 3]), engine.state())[..] else {
        panic!("this is not one triangle");
    };
    assert_eq!(whole.map(|v| v.color[0]), [200.0; 3]);
}

/// X, Y and Z have the same limits, with and without the clamp of the depth.
#[test]
fn a_shape_is_invisible_if_all_its_vertices_are_outside_one_limit() {
    let inside = [0.0, 0.0, 0.0, 2.0];
    for (axis, sign) in (0..3).flat_map(|axis| [(axis, 1.0), (axis, -1.0)]) {
        let at = |value: f32| {
            let mut position = inside;
            position[axis] = value * sign;
            vertex(position, 0.0)
        };
        let (limit, outside, opposite) = (at(2.0), at(2.0 * LIMIT), at(-2.0 * LIMIT));
        for (corners, is_visible) in [
            ([limit; 3], true),
            ([outside, outside, limit], true),
            ([outside, outside, opposite], true),
            ([outside; 3], false),
        ] {
            for commands in [commands(), with_clamp()] {
                let engine = commands.run();
                let name = format!("axis {axis}, sign {sign}, {corners:?}");
                let triangles = clip(&corners, engine.state());
                assert_eq!(!triangles.is_empty(), is_visible, "{name}");
                let [_, first, last] = corners;
                let is_drawn = is_rectangle_visible(&[first, last], engine.state());
                assert_eq!(is_drawn, is_visible, "rectangle: {name}");
            }
        }
    }
}

#[test]
fn different_limits_do_not_hide_a_triangle() {
    let corners = [
        [4.0, 0.0, 0.0, 2.0],
        [0.0, 4.0, 0.0, 2.0],
        [0.0, 0.0, 4.0, 2.0],
    ];
    let triangle = corners.map(|position| vertex(position, 0.0));
    for commands in [commands(), with_clamp()] {
        assert_eq!(clip(&triangle, commands.run().state()), [triangle]);
    }
}

#[test]
fn a_triangle_with_only_negative_w_is_not_visible() {
    // The vertices are not outside the same limit.
    let mut behind = [
        vertex([2.0, 2.0, 2.0, -1.0], 0.0),
        vertex([-2.0, -2.0, -2.0, -1.0], 0.0),
        vertex([0.0, 0.0, 0.5, -1.0], 0.0),
    ];
    let engine = with_clamp().run();
    assert_eq!(clip(&behind, engine.state()), NOTHING);
    behind[0].position[3] = 3.0;
    assert_ne!(clip(&behind, engine.state()), NOTHING);
}

#[test]
fn a_vertex_outside_the_screen_removes_the_triangle() {
    let mut triangle = triangle([0.0; 3]);
    triangle[1].position[0] = 2048.0;
    for commands in [commands(), with_clamp()] {
        assert_eq!(clip(&triangle, commands.run().state()), NOTHING);
    }
}

#[test]
fn a_vertex_that_clipping_removes_can_be_outside_the_screen() {
    let mut triangle = triangle([-3.0, 1.0, 1.0]);
    triangle[0].position[0] = -4000.0;
    assert_eq!(clip(&triangle, with_clamp().run().state()).len(), 2);
    // The new vertices are now also outside.
    triangle[0].position[0] = -6000.0;
    assert_eq!(clip(&triangle, with_clamp().run().state()), NOTHING);
}
