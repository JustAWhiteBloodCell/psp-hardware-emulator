use crate::{
    commands::{Commands, IDENTITY},
    geometry::*,
};

const VERTEX_TYPE: u32 = 0x12;
const BONE: u32 = 0x2A;
/// Two weights in floating point.
const TWO_WEIGHTS: u32 = 1 << 14 | 3 << 9;
const MATRIX_MODE: u32 = 0xC0;
const TEXTURE_MATRIX: u32 = 0x40;

/// The second bone multiplies with 2 and then adds (0, 0, 8).
const SECOND: [f32; 12] = [2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 8.0];

fn commands() -> Commands {
    Commands::new()
        .number(VERTEX_TYPE, TWO_WEIGHTS)
        .matrix(BONE, &[IDENTITY, SECOND].concat())
}

fn vertex(weights: [f32; 2]) -> Vertex {
    let mut all = [0.0; 8];
    all[..2].copy_from_slice(&weights);
    Vertex {
        position: [1.0, 2.0, 3.0],
        normal: [0.0, 1.0, 0.0],
        weights: all,
        ..Vertex::default()
    }
}

#[test]
fn the_position_is_the_sum_of_the_bones() {
    for (weights, expected) in [
        ([1.0, 0.0], [1.0, 2.0, 3.0]),
        ([0.0, 1.0], [2.0, 4.0, 14.0]),
        ([0.5, 0.5], [1.5, 3.0, 8.5]),
        // The sum of the weights can be different from 1.
        ([1.0, 1.0], [3.0, 6.0, 17.0]),
    ] {
        let position = transform(&vertex(weights), commands().run().state()).position;
        assert_eq!(position[..3], expected, "{weights:?}");
    }
}

/// Each sum keeps 16 bits, so a small part beside a large translation is lost.
#[test]
fn the_sums_keep_16_bits_after_each_bone() {
    let x = |first: f32, second: f32, input: f32| {
        let mut bones = [IDENTITY, IDENTITY];
        (bones[0][9], bones[1][9]) = (first, second);
        let commands = commands().matrix(BONE, &bones.concat());
        let mut vertex = vertex([1.0, 1.0]);
        vertex.position = [input, 0.0, 0.0];
        transform(&vertex, commands.run().state()).position[0]
    };
    let small = 1.0 / 256.0;
    // The last bit of 256 is 2^-7. The second bone moves the vertex back.
    assert_eq!(x(256.0, -256.0, small), small);
    assert_eq!(x(256.0, -256.0, 2.0 * small), 4.0 * small);
    assert_eq!(x(0.0, 0.0, small), 2.0 * small);
}

#[test]
fn a_type_without_weights_uses_no_bones() {
    let engine = commands().number(VERTEX_TYPE, 1 << 14).run();
    let position = transform(&vertex([0.0; 2]), engine.state()).position;
    assert_eq!(position[..3], [1.0, 2.0, 3.0]);
}

/// The texture matrix shows the normal after the bones.
#[test]
fn a_normal_does_not_move_with_the_bone() {
    let commands = commands()
        .matrix(TEXTURE_MATRIX, &IDENTITY)
        .number(MATRIX_MODE, 3 << 8 | 1);
    let texture = transform(&vertex([0.5, 0.5]), commands.run().state()).texture;
    assert_eq!(texture, [0.0, 1.5, 0.0]);
}
