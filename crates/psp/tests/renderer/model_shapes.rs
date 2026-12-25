//! Points, lines and rectangles with a transformation, compared with the reference in `geometry`.

use crate::{
    bench::{Bench, LINE_STRIP, LINES, OLD, POINTS, RECTANGLES, SMOOTH},
    fog::random_fog,
    geometry::{ClipVertex, Flat, Vertex, line, point, rectangle, transform},
    light::lights,
    model::{
        DEPTH_CLAMP, PROJECTION, Random, TYPE_WITH_NORMAL, assert_same, deep_bench, draw,
        draw_flat, gradient, identity, matrix,
    },
    smooth_lines::{SHOW_ALPHA, SMOOTH_LINES},
    software_gpu,
    transformation::{random_view, textured},
};
use psp_core::graphics_engine::state::State;
use sdl3::gpu::Device;

/// This number gives no pixel on the edge of a texel.
const END: f32 = 0.97;
const PRIMITIVES: [u32; 4] = [POINTS, LINES, LINE_STRIP, RECTANGLES];

fn flat_shapes(primitive: u32, vertices: &[ClipVertex], state: &State) -> Vec<Flat> {
    let pairs = vertices.as_chunks().0.iter();
    match primitive {
        POINTS => vertices.iter().flat_map(|v| point(v, state)).collect(),
        LINES => pairs.flat_map(|ends| line(ends, state)).collect(),
        LINE_STRIP => {
            let ends = vertices.array_windows();
            ends.flat_map(|ends| line(ends, state)).collect()
        }
        _ => pairs
            .flat_map(|corners| rectangle(corners, state))
            .collect(),
    }
}

fn compare(
    device: &Device,
    name: &str,
    commands: &[u32],
    primitive: u32,
    vertices: &[Vertex],
    tolerance: u8,
) {
    let mut bench = deep_bench(device);
    gradient(&mut bench);
    draw(
        &mut bench,
        commands,
        vertices,
        primitive | vertices.len() as u32,
    );
    // The reference gives each line of a strip its two vertices.
    let flat = if primitive == LINE_STRIP {
        LINES
    } else {
        primitive
    };
    let expected = draw_flat(device, commands, flat, |state| {
        let vertices: Vec<ClipVertex> = vertices.iter().map(|v| transform(v, state)).collect();
        flat_shapes(primitive, &vertices, state)
    });
    assert_same(name, &bench, &expected, tolerance);
}

/// The scenes use both values of the clamp, and also a culling that has no effect.
#[test]
fn shapes_have_the_pixels_of_the_reference() {
    software_gpu::run(
        "model_shapes::shapes_have_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=64 {
                let mut random = Random(seed);
                let primitive = PRIMITIVES[seed as usize % 4];
                let mut commands = random_view(&mut random);
                commands.extend([
                    DEPTH_CLAMP & !1 | (seed / 4 % 2),
                    0x1D00_0001, // culling
                    0x9B00_0000 | (seed / 8 % 2),
                ]);
                if seed > 32 && [LINES, LINE_STRIP].contains(&primitive) {
                    commands.push(SMOOTH_LINES);
                    commands.extend(SHOW_ALPHA);
                }
                let vertices: Vec<Vertex> = (0..40).map(|_| random.vertex(1.5)).collect();
                let name = format!("seed {seed}, primitive {primitive:#x}");
                compare(device, &name, &commands, primitive, &vertices, 0);
            }
        },
    );
}

/// The fog of a line changes, and the picture of the reference has only whole levels.
#[test]
fn shapes_with_light_and_fog_have_the_pixels_of_the_reference() {
    software_gpu::run(
        "model_shapes::shapes_with_light_and_fog_have_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=48 {
                let mut random = Random(seed);
                let primitive = PRIMITIVES[seed as usize % 4];
                let mut commands = random_view(&mut random);
                commands.extend(lights(&mut random));
                commands.extend(random_fog(&mut random));
                commands.extend([
                    DEPTH_CLAMP & !1 | (seed / 4 % 2),
                    TYPE_WITH_NORMAL,
                    SMOOTH & !1 | (seed / 8 % 2),
                ]);
                let mut vertices: Vec<Vertex> = (0..16).map(|_| random.vertex(1.5)).collect();
                for vertex in &mut vertices {
                    vertex.normal = std::array::from_fn(|_| random.float(1.0));
                }
                let name = format!("seed {seed}, primitive {primitive:#x}");
                let is_line = [LINES, LINE_STRIP].contains(&primitive);
                compare(
                    device,
                    &name,
                    &commands,
                    primitive,
                    &vertices,
                    is_line.into(),
                );
            }
        },
    );
}

/// W is always 1. The two draws round in different ways at the edge of a texel.
#[test]
fn shapes_have_the_texture_coordinates_of_the_reference() {
    software_gpu::run(
        "model_shapes::shapes_have_the_texture_coordinates_of_the_reference",
        |device| {
            for seed in 1..=32 {
                let mut random = Random(seed);
                let primitive = PRIMITIVES[seed as usize % 4];
                let texture = gradient(&mut Bench::new(device));
                let commands = [&identity()[..], &texture].concat();
                let mut vertices: Vec<Vertex> = (0..12).map(|_| random.vertex(1.0)).collect();
                for vertex in &mut vertices {
                    vertex.texture = [(); 2].map(|()| random.float(0.4) + 0.5);
                }
                let name = format!("seed {seed}, primitive {primitive:#x}");
                compare(device, &name, &commands, primitive, &vertices, 1);
            }
        },
    );
}

/// W is 1 for the first vertex and 2 for the second one, so the texture has a perspective.
#[test]
fn the_texture_of_a_rectangle_has_a_perspective() {
    software_gpu::run(
        "model_shapes::the_texture_of_a_rectangle_has_a_perspective",
        |device| {
            let mut bench = Bench::new(device);
            // W is Z.
            let mut projection = [0.0; 16];
            (projection[0], projection[5], projection[11]) = (1.0, 1.0, 1.0);
            let texture = textured(&mut bench);
            let commands = [&identity()[..], &texture, &matrix(PROJECTION, &projection)];
            let vertices = [([-1.0, -1.0, 1.0], [0.0; 2]), ([2.0, 2.0, 2.0], [END; 2])];
            let vertices = vertices.map(|(position, texture)| Vertex {
                position,
                texture,
                color: [255; 4],
                ..Vertex::default()
            });
            draw(&mut bench, &commands.concat(), &vertices, RECTANGLES | 2);
            bench.assert_pixels("perspective", |x, y| {
                let part = |at: u32| (f64::from(at) + 0.5) / 16.0;
                // S / W and T / W go from 0 to END / 2. 1 / W goes from 1 to 1/2 with X.
                let inverse_w = 1.0 - part(x) / 2.0;
                let texel = |at: u32| (part(at) * f64::from(END) / 2.0 / inverse_w * 16.0) as u32;
                OLD & 0xFF00_0000 | texel(x) | texel(y) << 8
            });
        },
    );
}
