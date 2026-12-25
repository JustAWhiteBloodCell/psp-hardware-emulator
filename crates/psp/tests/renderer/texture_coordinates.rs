//! The rules are in docs/hardware/graphics-engine.md#texture-coordinates-of-a-pixel.

use crate::{
    bench::{Bench, LINES, OLD, RECTANGLES, SIDE, TARGET, TRIANGLES},
    geometry::{
        Flat, Place, Vertex, line, line_texel, multiply, rectangle_texel, to_screen, transform,
        triangle, triangle_texel,
    },
    model::{DEPTH_CLAMP, Random, THROUGH_TYPE, draw},
    software_gpu,
    transformation::random_view,
};
use sdl3::gpu::Device;

const TEXTURE: u32 = 0x0830_0000;
const TEXTURE_SIDE: u32 = 256;
/// The blue of each texel. It shows that a pixel is in the shape.
const DRAWN: u8 = 0xFF;
const SEEDS: u32 = 300;

/// The red of each texel is its column, and its green is the line.
fn textured(device: &Device) -> Bench {
    let mut bench = Bench::new(device);
    let texels = (0..TEXTURE_SIDE * TEXTURE_SIDE).map(|at| 0xFF_0000 | at);
    bench.store(TEXTURE, &texels.collect::<Vec<u32>>());
    let commands = [
        0x1E00_0001,
        0xA000_0000 | TEXTURE & 0xFF_FFFF,
        0xA808_0000 | TEXTURE_SIDE,
        0xB800_0808,
        0xC300_0003,
        0xC900_0003,
    ];
    bench.run(&commands).unwrap();
    bench
}

/// Returns the number of pixels in the shape. The GE uses the last texel if there is no other one.
fn compare(bench: &Bench, name: &str, texel: impl Fn(Place) -> Option<[i64; 2]>) -> u32 {
    let mut count = 0;
    for (x, y) in (0..SIDE * SIDE).map(|at| (at % SIDE, at / SIDE)) {
        let [column, line, blue, _] = bench.pixel(x, y).to_le_bytes();
        if blue != DRAWN {
            continue;
        }
        let center = [x, y].map(|at| i64::from(at) * 16 + 8);
        let expected = texel(center).map_or([255; 2], |texel| texel.map(|at| at as u8));
        assert_eq!([column, line], expected, "{name}: ({x}, {y})");
        count += 1;
    }
    count
}

fn place([x, y]: [f32; 2]) -> Place {
    [x, y].map(|at| (at * 16.0) as i64)
}

pub fn corner(flat: &Flat) -> (Place, [f32; 3]) {
    let [x, y, _] = flat.position;
    (place([x, y]), flat.texture)
}

/// Large coordinates need the 24 bits of the last product.
fn random_vertices<const N: usize>(random: &mut Random, seed: u32) -> [Vertex; N] {
    let size = [2.0, 300.0][seed as usize % 2];
    [(); N].map(|()| Vertex {
        texture: [random.float(size), random.float(size)],
        ..random.vertex(1.5)
    })
}

/// The GE does not clip these shapes.
fn random_commands(random: &mut Random) -> Vec<u32> {
    [random_view(random), vec![DEPTH_CLAMP & !1]].concat()
}

#[test]
fn a_triangle_has_the_texels_of_the_reference() {
    software_gpu::run(
        "texture_coordinates::a_triangle_has_the_texels_of_the_reference",
        |device| {
            let mut count = 0;
            let mut bench = textured(device);
            for seed in 1..=SEEDS {
                let mut random = Random(seed);
                bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                let commands = random_commands(&mut random);
                let vertices: [Vertex; 3] = random_vertices(&mut random, seed);
                draw(&mut bench, &commands, &vertices, TRIANGLES | 3);
                let vertices = vertices.map(|vertex| transform(&vertex, bench.state()));
                let flat = triangle(&vertices, bench.state());
                let [corners] = flat.as_chunks().0 else {
                    continue;
                };
                let corners: [_; 3] = corners.each_ref().map(corner);
                count += compare(&bench, &format!("seed {seed}"), |pixel| {
                    triangle_texel(&corners, pixel, TEXTURE_SIDE.into())
                });
            }
            assert!(count > 1500, "{count} pixels");
        },
    );
}

#[test]
fn a_line_has_the_texels_of_the_reference() {
    software_gpu::run(
        "texture_coordinates::a_line_has_the_texels_of_the_reference",
        |device| {
            let mut count = 0;
            let mut bench = textured(device);
            for seed in 1..=SEEDS {
                let mut random = Random(seed);
                bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                let commands = random_commands(&mut random);
                let vertices: [Vertex; 2] = random_vertices(&mut random, seed);
                draw(&mut bench, &commands, &vertices, LINES | 2);
                let vertices = vertices.map(|vertex| transform(&vertex, bench.state()));
                let flat = line(&vertices, bench.state());
                let [ends] = flat.as_chunks().0 else {
                    continue;
                };
                let ends: [_; 2] = ends.each_ref().map(corner);
                count += compare(&bench, &format!("seed {seed}"), |pixel| {
                    line_texel(&ends, pixel, TEXTURE_SIDE.into())
                });
            }
            assert!(count > 500, "{count} pixels");
        },
    );
}

/// The two vertices can be at each pair of opposite corners.
#[test]
fn a_rectangle_has_the_texels_of_the_reference() {
    software_gpu::run(
        "texture_coordinates::a_rectangle_has_the_texels_of_the_reference",
        |device| {
            let mut count = 0;
            let mut bench = textured(device);
            for seed in 1..=SEEDS {
                let mut random = Random(seed);
                bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                let commands = random_commands(&mut random);
                let vertices: [Vertex; 2] = random_vertices(&mut random, seed);
                draw(&mut bench, &commands, &vertices, RECTANGLES | 2);
                let corners = vertices.map(|vertex| {
                    let vertex = transform(&vertex, bench.state());
                    let screen = to_screen(&vertex, bench.state())?;
                    let texture = vertex.texture.map(|at| multiply(at, screen.inverse_w));
                    Some((place(screen.position), texture))
                });
                let [Some(first), Some(second)] = corners else {
                    continue;
                };
                count += compare(&bench, &format!("seed {seed}"), |pixel| {
                    rectangle_texel(&[first, second], pixel, TEXTURE_SIDE.into())
                });
            }
            assert!(count > 4000, "{count} pixels");
        },
    );
}

/// The coordinates are texels, and Q is 1. The products of the large triangles have more than 32 bits.
#[test]
fn through_mode_has_the_same_steps() {
    software_gpu::run(
        "texture_coordinates::through_mode_has_the_same_steps",
        |device| {
            let mut count = 0;
            let mut bench = textured(device);
            for seed in 1..=SEEDS {
                let mut random = Random(seed);
                bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                let size = [40.0, 1900.0][seed as usize % 2];
                let vertices = [(); 3].map(|()| Vertex {
                    position: [random.float(size), random.float(size), 0.0],
                    texture: [random.float(500.0), random.float(500.0)],
                    ..Vertex::default()
                });
                draw(&mut bench, &[THROUGH_TYPE], &vertices, TRIANGLES | 3);
                let corners = vertices.map(|vertex| {
                    let ([x, y, _], [u, v]) = (vertex.position, vertex.texture);
                    (place([x, y]), [u, v, 1.0])
                });
                count += compare(&bench, &format!("seed {seed}"), |pixel| {
                    triangle_texel(&corners, pixel, 1.0)
                });
            }
            assert!(count > 4000, "{count} pixels");
        },
    );
}
