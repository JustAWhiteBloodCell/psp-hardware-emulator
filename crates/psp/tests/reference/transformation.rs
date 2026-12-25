use crate::{
    commands::{Commands, IDENTITY, PROJECTION, VIEW, VIEWPORT_CENTER, VIEWPORT_SCALE, WORLD},
    geometry::*,
};
use psp_core::graphics_engine::GraphicsEngine;

const SCREEN_OFFSET: u32 = 0x4C;
const DEPTH_CLAMP: u32 = 0x1C;
const VERTEX: Vertex = Vertex {
    position: [1.0, 1.0, 1.0],
    normal: [0.0, 0.0, 1.0],
    texture: [0.0, 0.0],
    color: [10, 20, 30, 40],
    weights: [0.0; 8],
    effects: Effects::NONE,
};

fn clip_vertex(position: [f32; 4]) -> ClipVertex {
    ClipVertex {
        position,
        ..transform(&VERTEX, Commands::new().run().state())
    }
}

/// The viewport moves the point 0 to this position.
fn center(x: f32, y: f32, depth: f32) -> Commands {
    Commands::new().floats(VIEWPORT_CENTER, &[x, y, depth])
}

fn screen(engine: &GraphicsEngine) -> Option<ScreenVertex> {
    to_screen(&clip_vertex([0.0, 0.0, 0.0, 1.0]), engine.state())
}

#[test]
fn a_position_goes_through_the_world_the_view_and_the_projection() {
    let world = [2.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 4.0, 1.0, 2.0, 3.0];
    let view = [0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -10.0];
    let mut projection = [0.0; 16];
    projection[0] = 1.0;
    projection[5] = 2.0;
    projection[10] = -1.0;
    projection[11] = -1.0;
    projection[14] = -2.0;
    let engine = Commands::new()
        .matrix(WORLD, &world)
        .matrix(VIEW, &view)
        .matrix(PROJECTION, &projection)
        .run();
    // The world position is (3, 5, 7), and the view position is (5, 3, -3).
    let vertex = transform(&VERTEX, engine.state());
    assert_eq!(vertex.position, [5.0, 6.0, 1.0, 3.0]);
}

/// X in clip coordinates. The world matrix has these numbers in the row for X, and the view adds
/// `view` to the result.
fn clip_x(position: [f32; 3], [x, y, z, translation]: [f32; 4], view: f32) -> f32 {
    let mut world = IDENTITY;
    (world[0], world[3], world[6], world[9]) = (x, y, z, translation);
    let mut matrix = IDENTITY;
    matrix[9] = view;
    let engine = Commands::new()
        .matrix(WORLD, &world)
        .matrix(VIEW, &matrix)
        .run();
    let vertex = Vertex { position, ..VERTEX };
    transform(&vertex, engine.state()).position[0]
}

/// 2^-15 is the last bit of 1.
const BIT: f32 = 1.0 / 32768.0;

#[test]
fn a_position_has_16_bits() {
    let row = [1.0, 0.0, 0.0, 0.0];
    for (x, expected) in [
        (1.0 + BIT, 1.0 + BIT),
        (1.0 + BIT * 0.75, 1.0),
        (-1.0 - BIT * 0.75, -1.0),
    ] {
        assert_eq!(clip_x([x, 0.0, 0.0], row, 0.0), expected, "{x}");
    }
}

#[test]
fn a_product_in_a_row_has_16_or_17_bits() {
    // (1 + BIT)^2 is 1 + 2 * BIT + a smaller part.
    let row = [1.0 + BIT, 0.0, 0.0, -1.0];
    assert_eq!(clip_x([1.0 + BIT, 0.0, 0.0], row, 0.0), 2.0 * BIT);
    // The products are 2 + 5 * BIT and -2 - BIT / 2. A result near 2 has only multiples of 2 * BIT.
    let row = [43694.0 * BIT, -43691.0 * BIT, 0.0, 0.0];
    assert_eq!(clip_x([1.5, 1.5, 0.0], row, 0.0), 5.0 * BIT);
}

/// The last bit of 1024 is 1/32. The sum is exact after the GE removes the smaller bits.
#[test]
fn the_largest_term_of_a_row_gives_the_last_bit() {
    let small = 3.0 / 64.0;
    for (position, expected) in [
        ([1.0, 1.0, 1.0], 1.0 / 32.0),
        ([-1.0, 1.0, 1.0], -1.0 / 32.0),
        ([1.0, 0.0, 0.0], small),
    ] {
        let row = [small, 1024.0, -1024.0, 0.0];
        assert_eq!(clip_x(position, row, 0.0), expected, "{position:?}");
    }
    let row = [1024.0, small, -1024.0, 0.0];
    assert_eq!(clip_x([1.0; 3], row, 0.0), 1.0 / 32.0);
}

/// Two translations become one number, and it has only 16 bits.
#[test]
fn the_three_matrices_become_one_matrix_first() {
    let row = |translation| [0.0, 0.0, 0.0, translation];
    assert_eq!(clip_x([0.0; 3], row(1.0 / 64.0), 1024.0), 1024.0);
    // The vertex moves the world position back to a small number, but the bits are lost.
    let x = clip_x([-1024.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0 / 64.0], 1024.0);
    assert_eq!(x, 0.0);
}

#[test]
fn a_vertex_without_light_keeps_its_color() {
    let engine = Commands::new().number(0x12, 7 << 2).run();
    let vertex = transform(&VERTEX, engine.state());
    assert_eq!(vertex.color, [10.0, 20.0, 30.0, 40.0]);
}

#[test]
fn the_viewport_and_the_offset_give_the_position_in_the_buffer() {
    let engine = center(2048.0, 2048.0, 32767.0)
        .floats(VIEWPORT_SCALE, &[240.0, -136.0, 32767.0])
        .number(SCREEN_OFFSET, 1808 * 16)
        .number(SCREEN_OFFSET + 1, 1912 * 16)
        .run();
    let expected = ScreenVertex {
        position: [360.0, 68.0],
        depth: 16383.0,
        inverse_w: 0.5,
    };
    let vertex = clip_vertex([1.0, 1.0, -1.0, 2.0]);
    assert_eq!(to_screen(&vertex, engine.state()), Some(expected));
}

#[test]
fn a_position_is_a_multiple_of_one_sixteenth() {
    for (x, expected) in [
        (100.0 + 15.0 / 256.0, 100.0),
        (100.0 + 16.0 / 256.0, 100.0 + 1.0 / 16.0),
        (100.0 + 31.0 / 256.0, 100.0 + 1.0 / 16.0),
        (100.0 + 32.0 / 256.0, 100.0 + 2.0 / 16.0),
    ] {
        let vertex = screen(&center(x, x, 0.0).run()).unwrap();
        assert_eq!(vertex.position, [expected; 2], "X and Y of {x}");
    }
}

/// The last bit of 2048 is 1/16, and the distance from the center loses its smaller bits first.
#[test]
fn a_position_near_a_large_center_goes_to_the_center() {
    let near = 15.0 / 256.0;
    for (center_x, x, expected) in [
        (2048.0, near, 2048.0),
        (2048.0, -near, 2048.0),
        (2048.0, -2.0 * near, 2048.0 - 1.0 / 16.0),
        (100.0, -near, 100.0 - 1.0 / 16.0),
    ] {
        let engine = center(center_x, center_x, 0.0).run();
        let vertex = clip_vertex([x, x, 0.0, 1.0]);
        let position = to_screen(&vertex, engine.state()).unwrap().position;
        assert_eq!(position, [expected; 2], "{x} from {center_x}");
    }
}

/// The GE multiplies with 1 / W, and this number is not exact.
#[test]
fn a_division_by_w_is_exact_only_for_a_power_of_2() {
    let engine = center(0.0, 0.0, 0.0)
        .floats(VIEWPORT_SCALE, &[16.0, 16.0, 32768.0])
        .run();
    for (w, expected, depth) in [
        (1.0, 16.0, 32768.0),
        (4.0, 16.0, 32768.0),
        (3.0, 16.0 - 1.0 / 16.0, 32767.0),
    ] {
        let vertex = to_screen(&clip_vertex([w; 4]), engine.state()).unwrap();
        assert_eq!(vertex.position, [expected; 2], "W {w}");
        assert_eq!(vertex.depth, depth, "W {w}");
    }
}

#[test]
fn a_position_before_the_offset_is_negative() {
    let engine = center(100.0, 100.0, 0.0)
        .number(SCREEN_OFFSET, 101 * 16)
        .run();
    assert_eq!(screen(&engine).unwrap().position, [-1.0, 100.0]);
}

#[test]
fn a_position_outside_the_screen_coordinates_has_no_result() {
    for (x, y, is_inside) in [
        (0.0, 0.0, true),
        (4095.9375, 4095.9375, true),
        (4096.0, 0.0, false),
        (0.0, 4096.0, false),
        (-1.0 / 256.0, 0.0, false),
        (0.0, -1.0 / 256.0, false),
    ] {
        let vertex = screen(&center(x, y, 0.0).run());
        assert_eq!(vertex.is_some(), is_inside, "{x}, {y}");
    }
}

#[test]
fn a_depth_outside_its_range_needs_the_clamp() {
    for (depth, limited) in [(-1.0, 0.0), (65536.0, 65535.0)] {
        let commands = center(0.0, 0.0, depth);
        assert_eq!(screen(&commands.run()), None, "{depth}");
        let vertex = screen(&commands.number(DEPTH_CLAMP, 1).run()).unwrap();
        assert_eq!(vertex.depth, limited);
    }
}

#[test]
fn a_w_of_zero_has_no_result() {
    let engine = Commands::new().number(DEPTH_CLAMP, 1).run();
    for position in [[1.0, 1.0, 1.0, 0.0], [0.0, 0.0, 0.0, 0.0]] {
        let vertex = to_screen(&clip_vertex(position), engine.state());
        assert_eq!(vertex, None, "{position:?}");
    }
}

#[test]
fn the_depth_range_contains_its_limits() {
    let engine = Commands::new().number(0xD6, 100).number(0xD7, 200).run();
    for (depth, is_inside) in [(99.0, false), (100.0, true), (200.0, true), (201.0, false)] {
        assert_eq!(
            is_in_depth_range(depth, engine.state()),
            is_inside,
            "{depth}"
        );
    }
}
