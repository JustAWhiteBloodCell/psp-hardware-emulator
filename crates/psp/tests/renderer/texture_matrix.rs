//! Texture coordinates from the texture matrix, compared with the reference in `geometry`.

use crate::{
    bench::{Bench, OLD, TRIANGLES},
    geometry::{Vertex, transform},
    model::{
        GRADIENT_TEXTURE, Random, TYPE_WITH_NORMAL, assert_same, deep_bench, draw, draw_reference,
        gradient, identity, matrix,
    },
    software_gpu,
    transformation::{large_triangle, textured},
};
use sdl3::gpu::Device;

const TEXTURE_MATRIX: u32 = 0x40;
/// This number gives no pixel on the edge of a texel.
const S: f32 = 0.0322;
/// The coordinate 1 is the last texel.
const CLAMP: u32 = 0xC700_0101;

/// The input is the position, U and V, the normal with the length 1, or the normal.
fn mapping(input: u32) -> u32 {
    0xC000_0001 | input << 8
}

/// The rows for S and T are random, and Q is the same for all vertices.
fn random_matrix(random: &mut Random, q: f32) -> Vec<u32> {
    let mut values: [f32; 12] = std::array::from_fn(|_| random.float(0.75));
    for column in 0..3 {
        values[column * 3 + 2] = 0.0;
    }
    values[11] = q;
    matrix(TEXTURE_MATRIX, &values)
}

fn compare(device: &Device, seed: u32) {
    let mut random = Random(seed);
    let q = [1.0, 0.5, 3.0, -1.0, 0.0][seed as usize % 5];
    let commands = [
        &identity()[..],
        &GRADIENT_TEXTURE,
        &[TYPE_WITH_NORMAL, CLAMP, mapping(seed % 4)],
        &[0x5100_0000 | (seed / 4 % 2)], // reversed normals
        &random_matrix(&mut random, q),
    ]
    .concat();
    let mut vertices: Vec<Vertex> = (0..12).map(|_| random.vertex(1.5)).collect();
    for vertex in &mut vertices {
        vertex.normal = std::array::from_fn(|_| random.float(1.0));
        vertex.texture = std::array::from_fn(|_| random.float(1.0));
    }
    // A normal with the length 0.
    vertices[0].normal = [0.0; 3];
    let mut bench = deep_bench(device);
    gradient(&mut bench);
    draw(&mut bench, &commands, &vertices, TRIANGLES | 12);
    let expected = draw_reference(device, &commands, |state| {
        let triangles = vertices.as_chunks().0.iter();
        triangles
            .map(|corners: &[Vertex; 3]| corners.each_ref().map(|v| transform(v, state)))
            .collect()
    });
    // The two draws round in different ways at the edge of a texel.
    assert_same(&format!("seed {seed}"), &bench, &expected, 1);
}

#[test]
fn a_texture_matrix_has_the_pixels_of_the_reference() {
    software_gpu::run(
        "texture_matrix::a_texture_matrix_has_the_pixels_of_the_reference",
        |device| (1..=40).for_each(|seed| compare(device, seed)),
    );
}

/// Texel N of a line has the red N. The filter uses 4 bits for the location between two centers.
fn linear_red(coordinate: f64) -> u32 {
    let sixteenths = ((coordinate - 0.5) * 16.0).floor() as i32;
    let red = |texel: i32| texel.rem_euclid(16);
    let (texel, part) = (sixteenths.div_euclid(16), sixteenths.rem_euclid(16));
    ((red(texel) * (16 - part) + red(texel + 1) * part) / 16) as u32
}

/// Q is 0.5 - X, so it is 0 at the column 12 and negative after it.
#[test]
fn each_pixel_divides_by_its_own_q() {
    software_gpu::run(
        "texture_matrix::each_pixel_divides_by_its_own_q",
        |device| {
            for magnify in [0, 1] {
                let mut bench = Bench::new(device);
                let texture = textured(&mut bench);
                // S is always the same, and T is 69 / 128 * Q.
                let q_matrix = [
                    0.0,
                    -0.539_062_5,
                    -1.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    S,
                    0.269_531_25,
                    0.5,
                ];
                let commands = [
                    &identity()[..],
                    &texture,
                    &[mapping(0), 0xC600_0000 | magnify << 8 | magnify],
                    &matrix(TEXTURE_MATRIX, &q_matrix),
                ];
                draw(
                    &mut bench,
                    &commands.concat(),
                    &large_triangle(0.0),
                    TRIANGLES | 3,
                );
                bench.assert_pixels(&format!("filter {magnify}"), |x, _| {
                    if x >= 12 {
                        // The last texel, also with the linear filter and without the clamp.
                        return OLD & 0xFF00_0000 | 0x0F0F;
                    }
                    let q = 0.5 - ((f64::from(x) + 0.5) / 8.0 - 1.0);
                    let coordinate = f64::from(S) / q * 16.0;
                    let red = match magnify {
                        0 => coordinate as u32,
                        _ => linear_red(coordinate),
                    };
                    OLD & 0xFF00_0000 | red | 8 << 8
                });
            }
        },
    );
}
