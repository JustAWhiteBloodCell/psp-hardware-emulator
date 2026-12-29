use super::*;

#[test]
fn the_vertex_type_has_nine_parts() {
    let argument = 1 << 23 | 7 << 18 | 2 << 14 | 2 << 11 | 1 << 9 | 3 << 7 | 2 << 5 | 7 << 2 | 1;
    let vertex_type = VertexType {
        texture: 1,
        color: 7,
        normal: 2,
        position: 3,
        weight: 1,
        index: 2,
        weight_count: 3,
        morph_count: 8,
        is_through: true,
    };
    assert_eq!(
        state(&[(0x12, argument)]).state().vertex_type(),
        vertex_type
    );
}

#[test]
fn the_screen_has_a_viewport_and_limits() {
    let engine = state(&[
        (0x42, ONE),
        (0x43, TWO),
        (0x44, HALF),
        (0x45, TWO),
        (0x46, HALF),
        (0x47, ONE),
        (0x4C, 0x7108),
        (0x4D, 0x0010),
        (0x15, pair(1, 2)),
        (0x16, pair(479, 271)),
        (0xD4, pair(3, 4)),
        (0xD5, pair(200, 100)),
        (0xD6, 0x1234),
        (0xD7, 0xFFFF),
        (0x1C, 1),
    ]);
    let viewport = Viewport {
        scale: [1.0, 2.0, 0.5],
        center: [2.0, 0.5, 1.0],
    };
    let area = |start, end| Area { start, end };
    let state = engine.state();
    assert_eq!(state.viewport(), viewport);
    assert_eq!(state.screen_offset(), (1808.5, 1.0));
    assert_eq!(state.region(), area((1, 2), (479, 271)));
    assert_eq!(state.scissor(), area((3, 4), (200, 100)));
    assert_eq!(state.depth_range(), (0x1234, 0xFFFF));
    assert!(state.is_depth_clamped());
}

#[test]
fn each_matrix_has_its_values() {
    let fill = |select: u32, first: u32, value: u32, count: usize| {
        let mut commands = vec![(select, first)];
        commands.extend(vec![(select + 1, value); count]);
        commands
    };
    let commands = [
        fill(0x2A, 84, ONE, 12),
        fill(0x3A, 0, TWO, 12),
        fill(0x3C, 0, HALF, 12),
        fill(0x3E, 0, ONE, 16),
        fill(0x40, 0, TWO, 12),
    ];
    let engine = state(&commands.concat());
    let state = engine.state();
    assert_eq!(state.bone_matrix(7), [1.0; 12]);
    assert_eq!(state.bone_matrix(6), [0.0; 12]);
    assert_eq!(state.world_matrix(), [2.0; 12]);
    assert_eq!(state.view_matrix(), [0.5; 12]);
    assert_eq!(state.projection_matrix(), [1.0; 16]);
    assert_eq!(state.texture_matrix(), [2.0; 12]);
}

/// See docs/hardware/graphics-engine.md#values-after-the-end-of-a-matrix
#[test]
fn a_draw_does_not_use_too_many_values_of_a_matrix() {
    let fill = |select: u32, count: usize| {
        let mut commands = vec![(select, 0)];
        commands.extend(vec![(select + 1, ONE); count]);
        commands.extend(vec![(select + 1, TWO); 200]);
        commands
    };
    let matrices = [(0x40, 12), (0x3E, 16), (0x3C, 12), (0x3A, 12), (0x2A, 96)];
    let engine = state(&matrices.map(|(select, count)| fill(select, count)).concat());
    let state = engine.state();
    for bone in 0..8 {
        assert_eq!(state.bone_matrix(bone), [1.0; 12]);
    }
    assert_eq!(state.world_matrix(), [1.0; 12]);
    assert_eq!(state.view_matrix(), [1.0; 12]);
    assert_eq!(state.projection_matrix(), [1.0; 16]);
    assert_eq!(state.texture_matrix(), [1.0; 12]);
}

#[test]
fn a_new_index_ends_the_loss_of_values() {
    let mut commands = vec![(0x3C, 12), (0x3D, ONE), (0x3C, 0xF0)];
    commands.extend(vec![(0x3D, TWO); 12]);
    assert_eq!(state(&commands).state().view_matrix(), [2.0; 12]);
}

#[test]
fn the_geometry_has_weights_sides_and_patches() {
    let commands = [
        (0x2C, ONE),
        (0x33, TWO),
        (0x1D, 1),
        (0x9B, 1),
        (0x50, 1),
        (0x51, 1),
        (0x36, 0x0804),
        (0x37, 2),
        (0x38, 1),
        (0x26, 1),
    ];
    let engine = state(&commands);
    let state = engine.state();
    assert_eq!(state.morph_weights(), [1.0, 0., 0., 0., 0., 0., 0., 2.0]);
    assert_eq!(state.culling(), Some(1));
    assert!(state.has_smooth_shading() && state.has_reversed_normals());
    let patch = Patch {
        divisions: (4, 8),
        primitive: 2,
        front_face: 1,
        is_culled: true,
    };
    assert_eq!(state.patch(), patch);
}
