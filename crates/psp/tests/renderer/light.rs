//! Light on vertices, compared with the reference in `geometry`.

use crate::{
    bench::{Bench, FORMAT_8888, SMOOTH, TRIANGLES},
    geometry::{Vertex, transform},
    model::{
        Random, TYPE_WITH_NORMAL, VIEW, WORLD, assert_same, deep_bench, draw, draw_reference, fit,
        float, identity, matrix,
    },
    software_gpu,
};
use psp_core::{fault::Fault, graphics_engine::state::State};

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
    }
    vertices[0].normal = [0.0; 3];
    vertices
}

#[test]
fn the_light_gives_the_colors_of_the_reference() {
    software_gpu::run(
        "light::the_light_gives_the_colors_of_the_reference",
        |device| {
            for seed in 1..=60 {
                let mut random = Random(seed);
                let lights = lights(&mut random);
                // The color of the last vertex has no rounding.
                let settings = [FORMAT_8888, SMOOTH & !1, TYPE_WITH_NORMAL];
                let commands = [&identity()[..], &settings, &lights].concat();
                let vertices = vertices(&mut random);
                let mut bench = deep_bench(device);
                draw(&mut bench, &commands, &vertices, TRIANGLES | 30);
                let triangles = |state: &State| {
                    let triangles = vertices.as_chunks().0.iter();
                    triangles
                        .map(|corners: &[Vertex; 3]| {
                            corners.each_ref().map(|v| transform(v, state))
                        })
                        .collect()
                };
                let expected = draw_reference(device, &commands, triangles);
                assert_same(&format!("seed {seed}"), &bench, &expected, 0);
            }
        },
    );
}

/// Without a light with a specular part, the second color is 0.
#[test]
fn a_separate_specular_color_is_a_fault() {
    software_gpu::run("light::a_separate_specular_color_is_a_fault", |device| {
        for (is_on, components, is_fault) in [(1, 1, true), (0, 1, false), (1, 2, false)] {
            let mut bench = deep_bench(device);
            let light = [
                LIGHTING,
                SEPARATE_SPECULAR,
                0x1800_0000 | is_on,
                0x5F00_0000 | components,
            ];
            let commands = [&identity()[..], &[TYPE_WITH_NORMAL], &light].concat();
            bench.run(&commands).unwrap();
            let result = run_draw(&mut bench);
            assert_eq!(result.is_err(), is_fault, "{is_on}, {components}");
        }
    });
}

fn run_draw(bench: &mut Bench) -> Result<(), Fault> {
    bench.run(&[0x1008_0000, 0x0120_0000, TRIANGLES | 3])
}
