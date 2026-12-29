//! Light on vertices, compared with the reference in `geometry`.

use crate::{
    bench::{FORMAT_8888, POINTS, SMOOTH, TRIANGLES},
    geometry::{Vertex, transform},
    model::{
        GRADIENT_TEXTURE, Random, TYPE_WITH_NORMAL, VIEW, WORLD, assert_same, deep_bench, draw,
        draw_reference, fit, float, gradient, identity, matrix,
    },
    software_gpu,
};
use psp_core::graphics_engine::state::State;
use sdl3::gpu::Device;
use std::ops::RangeInclusive;

const LIGHTING: u32 = 0x1700_0001;
const SEPARATE_SPECULAR: u32 = 0x5E00_0001;

/// Four lights of all kinds, a material and a scene that turns the normals.
pub fn lights(random: &mut Random) -> Vec<u32> {
    let mut commands = vec![LIGHTING, 0x5100_0000 | random.below(2)];
    commands.push(0x5300_0000 | random.below(8));
    // The colors of the material and the ambient light.
    commands.extend((0x54..0x59).map(|at| at << 24 | random.next() >> 8));
    commands.extend((0x5C..0x5E).map(|at| at << 24 | random.next() >> 10 & 0x3F_3F3F));
    commands.push(float(0x5B, power(random)));
    for light in 0..4 {
        commands.push((0x18 + light) << 24 | u32::from(random.below(4) != 0));
        commands.push((0x5F + light) << 24 | random.below(3) << 8 | random.below(3));
        let vector = 3 * light;
        commands.extend((0..3).map(|at| float(0x63 + vector + at, random.float(3.0))));
        commands.extend((0..3).map(|at| float(0x6F + vector + at, random.float(1.0))));
        commands.extend((0..3).map(|at| float(0x7B + vector + at, random.float(0.5) + 0.375)));
        commands.push(float(0x87 + light, power(random)));
        commands.push(float(0x8B + light, random.float(0.75)));
        commands.extend((0..3).map(|at| (0x8F + vector + at) << 24 | random.next() >> 8));
    }
    // One light has the position (0, 0, 0).
    let zero = 0x63 + 3 * random.below(4);
    commands.extend((zero..zero + 3).map(|at| float(at, 0.0)));
    commands.extend(scene(random));
    commands
}

fn power(random: &mut Random) -> f32 {
    let powers = [-1.0, 0.0, 0.25, 1.0, 2.75, 10.0, 60.0, 600.0];
    powers[random.below(8) as usize]
}

/// The world matrix changes the length of the normals. The view turns the viewer.
fn scene(random: &mut Random) -> Vec<u32> {
    let mut near = |change: f32| -> Vec<f32> {
        let turn = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
        let turn = turn.map(|value| fit(value + random.float(change)));
        turn.to_vec()
    };
    [matrix(WORLD, &near(0.5)), matrix(VIEW, &near(0.25))].concat()
}

fn vertices(random: &mut Random) -> Vec<Vertex> {
    let mut vertices: Vec<Vertex> = (0..30).map(|_| random.vertex(1.5)).collect();
    for vertex in &mut vertices {
        vertex.normal = std::array::from_fn(|_| random.float(1.0));
        // The center of a texel, so all pixels have the same texel.
        vertex.texture = [90.5 / 128.0, 40.5 / 128.0];
    }
    vertices[0].normal = [0.0; 3];
    vertices
}

/// Compares the light on random triangles with the reference. Each seed has other lights.
fn compare(device: &Device, seeds: RangeInclusive<u32>, settings: impl Fn(u32) -> Vec<u32>) {
    for seed in seeds {
        let mut random = Random(seed);
        let lights = lights(&mut random);
        let settings = settings(seed);
        let commands = [
            &identity()[..],
            &[FORMAT_8888, TYPE_WITH_NORMAL],
            &lights,
            &settings,
        ];
        let commands = commands.concat();
        let vertices = vertices(&mut random);
        let mut bench = deep_bench(device);
        gradient(&mut bench);
        draw(&mut bench, &commands, &vertices, TRIANGLES | 30);
        let triangles = |state: &State| {
            let triangles = vertices.as_chunks().0.iter();
            triangles
                .map(|corners: &[Vertex; 3]| corners.each_ref().map(|v| transform(v, state)))
                .collect()
        };
        let expected = draw_reference(device, &commands, triangles);
        assert_same(&format!("seed {seed}"), &bench, &expected, 0);
    }
}

#[test]
fn the_light_gives_the_colors_of_the_reference() {
    software_gpu::run(
        "light::the_light_gives_the_colors_of_the_reference",
        // The color of the last vertex has no rounding.
        |device| compare(device, 1..=60, |_| vec![SMOOTH & !1]),
    );
}

#[test]
fn a_separate_specular_color_is_added_after_the_texture() {
    software_gpu::run(
        "light::a_separate_specular_color_is_added_after_the_texture",
        |device| {
            compare(device, 1..=40, |seed| {
                let mut settings = vec![SEPARATE_SPECULAR, SMOOTH & !1 | (seed % 2)];
                if seed % 4 > 1 {
                    settings.extend(GRADIENT_TEXTURE);
                    let is_doubled = seed / 4 % 2;
                    settings.push(0xC900_0000 | is_doubled << 16 | (seed % 5));
                }
                settings
            });
        },
    );
}

/// In clear mode, the first color goes into the buffer without a change.
#[test]
fn clear_mode_has_no_second_color() {
    software_gpu::run("light::clear_mode_has_no_second_color", |device| {
        for (clear, is_added) in [(0xD300_0000, true), (0xD300_0101, false)] {
            let white = 0xFF_FFFF;
            let commands = [
                &identity()[..],
                &[FORMAT_8888, TYPE_WITH_NORMAL, LIGHTING, SEPARATE_SPECULAR],
                // A directional light to Z with diffuse and specular parts.
                &[0x1800_0001, 0x5F00_0001, float(0x65, 1.0)],
                &[0x5400_0000 | 0x40, 0x5700_0000 | white, 0x9100_0000 | white],
                &[clear],
            ];
            let corners = [[-1.0, -1.0], [3.0, -1.0], [-1.0, 3.0]];
            let vertices = corners.map(|[x, y]| Vertex {
                position: [x, y, 0.0],
                normal: [0.0, 0.0, 1.0],
                ..Vertex::default()
            });
            let mut bench = deep_bench(device);
            draw(&mut bench, &commands.concat(), &vertices, TRIANGLES | 3);
            let color = if is_added { white } else { 0x40 };
            assert_eq!(bench.pixel(3, 3) & white, color, "{clear:#x}");
        }
    });
}

/// A light directly in front of the vertex, so the cosine of its angle is 1.
#[test]
fn a_vertex_at_the_limit_of_a_spot_has_light() {
    software_gpu::run(
        "light::a_vertex_at_the_limit_of_a_spot_has_light",
        |device| {
            let red = 0xFF;
            // The next larger number with 16 bits.
            let next = 1.0 + 1.0 / 32768.0;
            for (limit, expected) in [(1.0, red), (next, 0)] {
                let commands = [
                    &identity()[..],
                    &[FORMAT_8888, TYPE_WITH_NORMAL, LIGHTING],
                    // A spot light with a diffuse part, at (0, 0, 1) and with the direction Z.
                    &[0x1800_0001, 0x5F00_0200, float(0x65, 1.0), float(0x71, 1.0)],
                    &[float(0x7B, 1.0), float(0x8B, limit)],
                    &[0x5400_0000, 0x5600_0000 | red, 0x9000_0000 | red],
                ];
                let vertex = Vertex {
                    normal: [0.0, 0.0, 1.0],
                    ..Vertex::default()
                };
                let mut bench = deep_bench(device);
                draw(&mut bench, &commands.concat(), &[vertex], POINTS | 1);
                assert_eq!(bench.pixel(8, 8) & 0xFF_FFFF, expected, "limit {limit}");
            }
        },
    );
}
