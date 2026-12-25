use crate::{
    commands::{Commands, IDENTITY, VIEW, WORLD},
    geometry::*,
};

const REVERSED_NORMALS: u32 = 0x51;
const LIGHT_TYPE: u32 = 0x5F;
const LIGHT_POSITION: u32 = 0x63;
const TEXTURE_MATRIX: u32 = 0x40;
const SCALE_AND_OFFSET: u32 = 0x48;
const MAPPING: u32 = 0xC0;
const LIGHTS: u32 = 0xC1;
const VERTEX: Vertex = Vertex {
    position: [1.0, 2.0, 3.0],
    normal: [0.0, 0.0, 2.0],
    texture: [0.5, 0.25],
    color: [0; 4],
    weights: [0.0; 8],
    effects: Effects::NONE,
};

fn texture(commands: &Commands) -> [f32; 3] {
    transform(&VERTEX, commands.run().state()).texture
}

fn scaled() -> Commands {
    Commands::new().floats(SCALE_AND_OFFSET, &[2.0, 4.0, 0.5, -1.0])
}

#[test]
fn the_coordinates_have_a_scale_and_an_offset() {
    for mode in [0, 3] {
        let commands = scaled().number(MAPPING, mode);
        assert_eq!(texture(&commands), [1.5, 0.0, 1.0], "mode {mode}");
    }
}

#[test]
fn the_texture_matrix_has_four_inputs() {
    // The columns multiply X with 2, Y with 4 and Z with 8, and then add 1, 0 and 0.5.
    let matrix = [2.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 8.0, 1.0, 0.0, 0.5];
    for (input, expected) in [
        (0, [3.0, 8.0, 24.5]),
        (1, [2.0, 1.0, 0.5]),
        (2, [1.0, 0.0, 8.5]),
        (3, [1.0, 0.0, 16.5]),
    ] {
        let commands = scaled()
            .matrix(TEXTURE_MATRIX, &matrix)
            .number(MAPPING, input << 8 | 1);
        assert_eq!(texture(&commands), expected, "input {input}");
    }
}

#[test]
fn the_texture_matrix_has_the_precision_of_the_ge() {
    let mut matrix = [0.0; 12];
    matrix[0] = 1.0;
    matrix[9] = 256.0;
    let commands = Commands::new()
        .matrix(TEXTURE_MATRIX, &matrix)
        .number(MAPPING, 1);
    // The last bit of 256 is 2^-7.
    for (x, expected) in [(1.0 / 128.0, 256.0 + 1.0 / 128.0), (1.0 / 256.0, 256.0)] {
        let vertex = Vertex {
            position: [x, 0.0, 0.0],
            ..VERTEX
        };
        let texture = transform(&vertex, commands.run().state()).texture;
        assert_eq!(texture[0], expected, "{x}");
    }
}

#[test]
fn a_q_of_0_or_less_gives_the_last_texel() {
    assert_eq!(divide_by_q([1.0, 2.0, 4.0], 8.0), [0.25, 0.5]);
    for q in [0.0, -1.0] {
        assert_eq!(divide_by_q([1.0, 2.0, q], 8.0), [0.9375; 2]);
    }
}

#[test]
fn reversed_normals_change_the_input_of_the_texture_matrix() {
    let mut matrix = [0.0; 12];
    matrix[6] = 1.0;
    let commands = Commands::new()
        .matrix(TEXTURE_MATRIX, &matrix)
        .number(REVERSED_NORMALS, 1);
    for (input, expected) in [(2, -1.0), (3, -2.0)] {
        let commands = commands.clone().number(MAPPING, input << 8 | 1);
        assert_eq!(texture(&commands)[0], expected, "input {input}");
    }
}

#[test]
fn the_environment_uses_the_directions_of_two_lights() {
    // The world matrix turns the normal from Z to Y.
    let world = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    let commands = Commands::new()
        .matrix(WORLD, &world)
        .floats(LIGHT_POSITION + 3, &[0.0, 5.0, 0.0])
        .floats(LIGHT_POSITION + 6, &[0.0, -3.0, 4.0])
        .number(MAPPING, 2);
    let first = texture(&commands.clone().number(LIGHTS, 2 << 8 | 1));
    let second = texture(&commands.number(LIGHTS, 1 << 8 | 2));
    assert!(close(first, [1.0, 0.2, 1.0]), "{first:?}");
    assert!(close(second, [0.2, 1.0, 1.0]), "{second:?}");
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}

/// Light 0 gives S. The normal of the vertex is Z.
fn environment(kind: u32, position: [f32; 3]) -> Commands {
    Commands::new()
        .number(LIGHT_TYPE, kind)
        .floats(LIGHT_POSITION, &position)
        .number(MAPPING, 2)
}

#[test]
fn the_environment_uses_the_direction_from_the_vertex_to_a_light_with_a_place() {
    // The vertex is at (1, 2, 3), so the direction is (3, 0, 4) with the length 5.
    for (kind, expected) in [(0, 1.0 + 7.0 / 69_f32.sqrt()), (1 << 8, 1.8), (2 << 8, 1.8)] {
        let [s, t, q] = texture(&environment(kind, [4.0, 2.0, 7.0]));
        assert!(
            close([s, t, q], [expected / 2.0, s, 1.0]),
            "{kind:#x}: {s}, {t}"
        );
    }
}

#[test]
fn a_light_without_a_direction_gives_the_middle_of_the_environment() {
    for (kind, position) in [(0, [0.0; 3]), (1 << 8, VERTEX.position)] {
        assert_eq!(texture(&environment(kind, position)), [0.5, 0.5, 1.0]);
    }
}

#[test]
fn a_normal_with_the_length_0_gives_the_middle_of_the_environment() {
    let vertex = Vertex {
        normal: [0.0; 3],
        ..VERTEX
    };
    let engine = environment(0, [0.0, 0.0, 1.0]).run();
    assert_eq!(transform(&vertex, engine.state()).texture, [0.5, 0.5, 1.0]);
}

#[test]
fn the_environment_uses_the_direction_between_a_specular_light_and_the_viewer() {
    let mut view = IDENTITY;
    (view[2], view[5], view[8]) = (0.0, 2.0, 0.0);
    // The light is in the direction Z, and the viewer is in the direction Y.
    for (components, expected) in [(0, 2.0), (1, 1.0 + 0.5_f32.sqrt()), (2, 2.0)] {
        let commands = environment(components, [0.0, 0.0, 3.0]).matrix(VIEW, &view);
        let [s, t, q] = texture(&commands);
        assert!(
            close([s, t, q], [expected / 2.0, s, 1.0]),
            "{components}: {s}"
        );
    }
}
