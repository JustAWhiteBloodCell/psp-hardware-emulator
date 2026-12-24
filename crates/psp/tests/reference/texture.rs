use crate::{commands::Commands, commands::WORLD, geometry::*};

const REVERSED_NORMALS: u32 = 0x51;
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
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(close(first, [1.0, 0.2, 1.0]), "{first:?}");
    assert!(close(second, [0.2, 1.0, 1.0]), "{second:?}");
}
