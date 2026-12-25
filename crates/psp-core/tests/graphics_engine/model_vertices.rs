//! Vertices without through mode. See docs/hardware/graphics-engine.md#vertex-type

use super::vertices::{INDEX_DATA, Points, TEXTURE_ON, VERTEX_DATA, VERTICES};
use psp_core::graphics_engine::renderer::{Effects, Vertex};

const BITS_8: u32 = 1;
const BITS_16: u32 = 2;
const FLOAT: u32 = 3;
const TEXTURE: u32 = 0;
const COLOR: u32 = 2;
const NORMAL: u32 = 5;
const POSITION: u32 = 7;
const WEIGHT: u32 = 9;
const INDEX: u32 = 11;
const WEIGHT_COUNT: u32 = 14;
const MORPH_COUNT: u32 = 18;
const RGB565: u32 = 4;
const RGBA8888: u32 = 7;

const MORPH_WEIGHT: u32 = 0x2C00_0000;
const TEXTURE_MAPPING: u32 = 0xC000_0000;

/// The argument of a command that sets this number.
fn float(value: f32) -> u32 {
    value.to_bits() >> 8
}

fn draw(vertices: &[u32], kind: u32, commands: &[u32]) -> Vertex {
    Points::new(vertices).draw(kind, commands, 1).unwrap()[0]
}

#[test]
fn numbers_of_8_bits_are_parts_of_128() {
    let kind = BITS_8 << TEXTURE | BITS_8 << NORMAL | BITS_8 << POSITION | BITS_8 << WEIGHT;
    let kind = kind | 1 << WEIGHT_COUNT;
    // Weights 64 and 128, texture 255 and 1, normal 127, -128 and 0, and position -1, 64 and 32.
    let vertex = draw(&[0x01FF_8040, 0xFF00_807F, 0x0000_2040], kind, &[]);
    let expected = Vertex {
        position: [-0.0078125, 0.5, 0.25],
        normal: [0.9921875, -1.0, 0.0],
        texture: [1.9921875, 0.0078125],
        color: [0; 4],
        weights: [0.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        effects: Effects::NONE,
    };
    assert_eq!(vertex, expected);
}

#[test]
fn numbers_of_16_bits_are_parts_of_32768() {
    let kind = BITS_16 << TEXTURE | BITS_16 << NORMAL | BITS_16 << POSITION | BITS_16 << WEIGHT;
    let data = [
        0xC000_8000, // The weight and U
        0x4000_4000, // V and the normal
        0x2000_8000,
        0xE000_4000, // The position
        0x0000_8000,
    ];
    let expected = Vertex {
        position: [0.5, -0.25, -1.0],
        normal: [0.5, -1.0, 0.25],
        texture: [1.5, 0.5],
        color: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        effects: Effects::NONE,
    };
    assert_eq!(draw(&data, kind, &[]), expected);
}

#[test]
fn floating_point_numbers_do_not_change() {
    let kind = FLOAT << TEXTURE | FLOAT << NORMAL | FLOAT << POSITION | FLOAT << WEIGHT;
    let kind = kind | 7 << WEIGHT_COUNT;
    let numbers: [f32; 16] = std::array::from_fn(|index| f32::from(index as u8) - 7.5);
    let expected = Vertex {
        position: [5.5, 6.5, 7.5],
        normal: [2.5, 3.5, 4.5],
        texture: [0.5, 1.5],
        color: [0; 4],
        weights: [-7.5, -6.5, -5.5, -4.5, -3.5, -2.5, -1.5, -0.5],
        effects: Effects::NONE,
    };
    assert_eq!(draw(&numbers.map(f32::to_bits), kind, &[]), expected);
}

#[test]
fn a_depth_in_model_coordinates_has_no_limits() {
    let data = [0.0_f32, 0.0, -1e6].map(f32::to_bits);
    assert_eq!(draw(&data, FLOAT << POSITION, &[]).position[2], -1e6);
}

/// The position has a size of 12, so two morph vertices have a size of 24.
#[test]
fn morph_vertices_are_mixed_with_their_weights() {
    let numbers = [
        1.0_f32, 2.0, 3.0, 10.0, 20.0, 30.0, 5.0, 6.0, 7.0, 8.0, 8.0, 8.0,
    ];
    let kind = FLOAT << POSITION | 1 << MORPH_COUNT;
    let weights = [
        MORPH_WEIGHT | float(0.5),
        MORPH_WEIGHT | 1 << 24 | float(0.25),
        // There is no third morph vertex.
        MORPH_WEIGHT | 2 << 24 | float(9.0),
    ];
    let mut points = Points::new(&numbers.map(f32::to_bits));
    let vertices = points.draw(kind, &weights, 2).unwrap();
    assert_eq!(vertices[0].position, [3.0, 6.0, 9.0]);
    assert_eq!(vertices[1].position, [4.5, 5.0, 5.5]);
    assert_eq!(points.bench.read(VERTICES), VERTEX_DATA + 48);
}

/// Each product and each sum keeps 16 bits, so a small part beside a large number is lost.
#[test]
fn morphing_has_the_precision_of_the_ge() {
    let kind = FLOAT << POSITION | 2 << MORPH_COUNT;
    let weights = [1.0, -1.0, 1.0].into_iter().zip(0..);
    let weights: Vec<u32> = weights
        .map(|(weight, index)| MORPH_WEIGHT | index << 24 | float(weight))
        .collect();
    // 256 has 7 bits after the point, and this number is less than the last one.
    let small = 1.0 / 256.0;
    // The first number after 1 that has 24 bits, and the largest one with 16 bits.
    let (long, short) = (1.0 + f32::EPSILON, 2.0 - 1.0 / 32768.0);
    let numbers = [
        [256.0, small, long],
        [small, 256.0, 0.0],
        [-256.0, 256.0, 0.0],
    ];
    let data = numbers.concat().into_iter().map(f32::to_bits);
    let vertex = draw(&data.collect::<Vec<u32>>(), kind, &weights);
    assert_eq!(vertex.position, [0.0, 0.0, 1.0]);

    let kind = FLOAT << POSITION | 1 << MORPH_COUNT;
    let vertex = draw(
        &[short, 0.0, 0.0, 0.0, 0.0, 0.0].map(f32::to_bits),
        kind,
        &[MORPH_WEIGHT | float(short)],
    );
    // The exact product is 4 - 2^-13 + 2^-30.
    assert_eq!(vertex.position[0], 4.0 - 1.0 / 8192.0);
}

#[test]
fn one_morph_vertex_ignores_the_weight() {
    let data = [1.0_f32, 2.0, 3.0].map(f32::to_bits);
    let vertex = draw(&data, FLOAT << POSITION, &[MORPH_WEIGHT | float(0.5)]);
    assert_eq!(vertex.position, [1.0, 2.0, 3.0]);
}

#[test]
fn morphing_changes_all_parts_and_the_weights_of_the_bones() {
    let kind = BITS_8 << TEXTURE | BITS_8 << NORMAL | BITS_8 << POSITION | BITS_8 << WEIGHT;
    let kind = kind | RGBA8888 << COLOR | 1 << MORPH_COUNT;
    let data = [
        0x0040_4080, // The weight, U and V
        0x4030_2010,
        0x4040_4040, // The normal, and X of the position
        0x0000_4040,
        0x0080_8040,
        0xFFFF_FF01,
        0x0000_0000,
        0x0000_0000,
    ];
    let weights = [
        MORPH_WEIGHT | float(1.0),
        MORPH_WEIGHT | 1 << 24 | float(0.75),
    ];
    let expected = Vertex {
        position: [0.5; 3],
        normal: [0.5; 3],
        texture: [1.25; 2],
        // 16 + 0.75 = 16.75, and 32 + 191.25 = 223.25.
        color: [16, 223, 239, 255],
        // 1 + 0.5 * 0.75
        weights: [1.375, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        effects: Effects::NONE,
    };
    assert_eq!(draw(&data, kind, &weights), expected);
}

#[test]
fn a_mixed_color_has_limits() {
    let kind = RGBA8888 << COLOR | BITS_8 << POSITION | 1 << MORPH_COUNT;
    let weights = [
        MORPH_WEIGHT | float(-1.0),
        MORPH_WEIGHT | 1 << 24 | float(2.0),
    ];
    let vertex = draw(&[0x00FF_0010, 0, 0x0000_FF08, 0], kind, &weights);
    assert_eq!(vertex.color, [0, 255, 0, 0]);
}

#[test]
fn a_mixed_color_without_alpha_is_opaque() {
    let kind = RGB565 << COLOR | BITS_8 << POSITION | 1 << MORPH_COUNT;
    let weights = [
        MORPH_WEIGHT | float(0.5),
        MORPH_WEIGHT | 1 << 24 | float(0.0),
    ];
    let vertex = draw(&[0x0000_FFFF, 0, 0, 0], kind, &weights);
    assert_eq!(vertex.color, [127, 127, 127, 255]);
}

#[test]
fn indices_select_groups_of_morph_vertices() {
    let numbers: [f32; 18] = std::array::from_fn(|index| f32::from(index as u8));
    let mut points = Points::new(&numbers.map(f32::to_bits));
    points.bench.store(INDEX_DATA, &[2]);
    let kind = FLOAT << POSITION | BITS_16 << INDEX | 1 << MORPH_COUNT;
    let weights = [MORPH_WEIGHT | 1 << 24 | float(1.0)];
    let vertices = points.draw(kind, &weights, 1).unwrap();
    assert_eq!(vertices[0].position, [15.0, 16.0, 17.0]);
}

/// The other modes calculate the coordinates from the position, the normal or the lights.
#[test]
fn only_some_texture_modes_need_texture_coordinates() {
    let is_ok = |mapping: u32| {
        let commands = [TEXTURE_ON, TEXTURE_MAPPING | mapping];
        let kind = BITS_16 << POSITION;
        Points::new(&[0; 4]).draw(kind, &commands, 1).is_ok()
    };
    for (mapping, expected) in [
        (0, false),
        (3, false),
        (0x101, false),
        (0x001, true),
        (0x201, true),
        (0x002, true),
    ] {
        assert_eq!(is_ok(mapping), expected, "{mapping:#x}");
    }
}
