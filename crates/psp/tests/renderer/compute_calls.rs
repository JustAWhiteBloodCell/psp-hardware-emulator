//! One call of a compute shader calculates all waiting draws. See docs/design.md#transformation

use crate::{
    bench::{Bench, FORMAT_8888, LINE_STRIP, LINES, POINTS, RECTANGLES, SMOOTH, TRIANGLES},
    bones::{bones, set_weights, weighted},
    geometry::Vertex,
    light::lights,
    model::{
        DEPTH_CLAMP, Random, THROUGH_TYPE, TYPE_WITH_NORMAL, VERTEX_TYPE, VERTICES, VIEWPORT,
        WORLD, assert_same, deep_bench, float, identity, matrix, words,
    },
    software_gpu,
    transformation::random_view,
};
use psp_core::fault::Fault;
use sdl3::gpu::Device;

const LIGHT_OFF: u32 = 0x1700_0000;
/// Each draw can have this number of bytes for its vertices.
const SPACE: u32 = 0x4000;
const FOG: [u32; 3] = [0x1F00_0001, 0xCD3F_8000, 0xCE3F_0000];

/// Draws after each other. The vertices are in the memory from the start.
struct Draws {
    vertices: Vec<Vec<u32>>,
    commands: Vec<Vec<u32>>,
}

impl Draws {
    fn bench(&self, device: &Device) -> Bench {
        let mut bench = deep_bench(device);
        for (at, vertices) in (VERTICES..).step_by(SPACE as usize).zip(&self.vertices) {
            bench.store(at, vertices);
        }
        bench.run(&identity()).unwrap();
        bench
    }

    fn in_one_list(&self, device: &Device) -> Bench {
        let mut bench = self.bench(device);
        bench.run(&self.commands.concat()).unwrap();
        bench
    }

    fn in_many_lists(&self, device: &Device) -> Bench {
        let mut bench = self.bench(device);
        for commands in &self.commands {
            bench.run(commands).unwrap();
        }
        bench
    }

    fn random(random: &mut Random, count: u32) -> Self {
        let draws = (0..count).map(|number| random_draw(random, number));
        let (vertices, commands) = draws.unzip();
        Self { vertices, commands }
    }

    /// Triangles with the same settings.
    fn plain(count: u32, vertices_in_draw: u32) -> Self {
        let mut random = Random(5);
        let mut vertices = || {
            let vertices = (0..vertices_in_draw).map(|_| random.vertex(1.0));
            words(&vertices.collect::<Vec<_>>(), 0, false)
        };
        Self {
            vertices: (0..count).map(|_| vertices()).collect(),
            commands: (0..count)
                .map(|number| draw(number, TRIANGLES | vertices_in_draw).to_vec())
                .collect(),
        }
    }
}

fn draw(number: u32, command: u32) -> [u32; 3] {
    let at = VERTICES + number * SPACE;
    let high = 0x1000_0000 | (at >> 24) << 16;
    [high, 0x0100_0000 | at & 0xFF_FFFF, command]
}

/// The vertices and the commands with all settings of the draw.
fn random_draw(random: &mut Random, number: u32) -> (Vec<u32>, Vec<u32>) {
    // The shaders calculate 64 vertices or triangles in a group.
    let count = [1, 2, 3, 12, 63, 64, 65, 129, 192, 195][random.below(10) as usize];
    let mut vertices: Vec<Vertex> = (0..count).map(|_| random.vertex(1.25)).collect();
    let weights = random.below(8) + 1;
    let kind = [
        VERTEX_TYPE,
        TYPE_WITH_NORMAL,
        THROUGH_TYPE,
        weighted(weights),
    ][random.below(4) as usize];
    let mut weight_count = 0;
    if kind == THROUGH_TYPE {
        for vertex in &mut vertices {
            vertex.position = vertex.position.map(|at| at * 8.0 + 8.0);
        }
    } else if kind != VERTEX_TYPE {
        for vertex in &mut vertices {
            vertex.normal = std::array::from_fn(|_| random.float(1.0));
        }
    }
    let mut commands = random_view(random);
    if kind == weighted(weights) {
        weight_count = weights;
        set_weights(&mut vertices, random, weights);
        commands.extend(bones(random, weights));
    }
    if random.below(4) == 0 {
        // No shape of this draw is on the screen.
        for vertex in &mut vertices {
            vertex.position[0] += 4000.0;
        }
    }
    let settings = [lights(random), vec![LIGHT_OFF]];
    commands.extend(&settings[random.below(2) as usize]);
    commands.extend(FOG);
    commands.extend([
        FOG[0] & !1 | random.below(2),
        0xCF00_0000 | random.next() >> 8, // the color of the fog
        SMOOTH & !1 | random.below(2),
        DEPTH_CLAMP & !1 | random.below(2),
        0x1D00_0000 | random.below(2), // culling
        0x9B00_0000 | random.below(2),
        FORMAT_8888,
        kind,
    ]);
    let primitives = [
        TRIANGLES,
        TRIANGLES,
        POINTS,
        LINES,
        LINE_STRIP,
        0x0404_0000,
        0x0405_0000,
        RECTANGLES,
    ];
    let primitive = primitives[random.below(8) as usize];
    commands.extend(draw(number, primitive | count));
    let words = words(
        &vertices,
        weight_count as usize,
        kind != VERTEX_TYPE && kind != THROUGH_TYPE,
    );
    (words, commands)
}

#[test]
fn different_draws_have_the_same_pixels_in_one_call() {
    software_gpu::run(
        "compute_calls::different_draws_have_the_same_pixels_in_one_call",
        |device| {
            for seed in 1..=12 {
                let draws = Draws::random(&mut Random(seed), 24);
                let one = draws.in_one_list(device);
                let many = draws.in_many_lists(device);
                assert_same(&format!("seed {seed}"), &one, &many, 0);
            }
        },
    );
}

/// The settings change between two draws of one list.
#[test]
fn a_draw_has_the_settings_from_before_it() {
    software_gpu::run(
        "compute_calls::a_draw_has_the_settings_from_before_it",
        |device| {
            let turned = [0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
            let light = lights(&mut Random(3));
            let fog = [&FOG[..], &[0xCF20_40FF]].concat();
            let changes = [
                ("the world matrix", matrix(WORLD, &turned)),
                ("the viewport", vec![float(VIEWPORT, 3.0)]),
                ("the light", light),
                ("the fog", fog),
                ("smooth colors", vec![SMOOTH]),
            ];
            for (name, change) in changes {
                let mut draws = Draws::plain(2, 66);
                let last = draws.in_one_list(device);
                draws.commands[1].splice(0..0, change);
                let one = draws.in_one_list(device);
                let many = draws.in_many_lists(device);
                assert_same(name, &one, &many, 0);
                let colors = |bench: &Bench| {
                    let places = (0..16).flat_map(|y| (0..16).map(move |x| (x, y)));
                    let colors = places.map(|(x, y)| bench.pixel(x, y));
                    colors.collect::<Vec<_>>()
                };
                assert_ne!(colors(&one), colors(&last), "{name} has no effect");
            }
        },
    );
}

/// The two calls are for the vertices and for the shapes.
#[test]
fn a_list_needs_two_calls() {
    software_gpu::run("compute_calls::a_list_needs_two_calls", |device| {
        for count in [1, 2, 100] {
            let bench = Draws::plain(count, 66).in_one_list(device);
            let calls = bench.renderer.borrow().compute_calls();
            assert_eq!(calls, 2, "{count} draws");
        }
    });
}

/// A heavy scene has thousands of draws with one target.
#[test]
fn a_list_with_many_draws_needs_two_calls() {
    software_gpu::run(
        "compute_calls::a_list_with_many_draws_needs_two_calls",
        |device| {
            let mut draws = Draws::plain(10, 66);
            draws.commands = vec![draws.commands.concat(); 60];
            let one = draws.in_one_list(device);
            assert_same("600 draws", &one, &draws.in_many_lists(device), 0);
            assert_eq!(one.renderer.borrow().compute_calls(), 2);
        },
    );
}

/// Nothing reads the pixels between the lists, so the draws of all lists wait for the same calls.
#[test]
fn lists_without_a_reader_share_their_calls() {
    software_gpu::run(
        "compute_calls::lists_without_a_reader_share_their_calls",
        |device| {
            let draws = Draws::random(&mut Random(5), 6);
            let mut bench = draws.bench(device);
            for commands in &draws.commands {
                bench.run_without_a_reader(commands).unwrap();
            }
            assert_eq!(bench.renderer.borrow().compute_calls(), 0);
            assert_same("lists", &bench, &draws.in_many_lists(device), 0);
            assert_eq!(bench.renderer.borrow().compute_calls(), 2);
        },
    );
}

/// A result triangle has 3 x 76 bytes, and 3 x 8 bytes for the CPU. Each shape has two of them.
const SHAPE: usize = 2 * 3 * (76 + 8);

/// A buffer of the GPU has a limit, so a list can need more calls.
#[test]
fn draws_that_do_not_fit_in_a_buffer_have_the_same_pixels() {
    software_gpu::run(
        "compute_calls::draws_that_do_not_fit_in_a_buffer_have_the_same_pixels",
        |device| {
            // Each of the 10 draws has 22 shapes.
            let draws = Draws::plain(10, 66);
            let expected = draws.in_one_list(device);
            for (shapes, calls) in [(22, 20), (43, 20), (44, 10), (219, 4), (220, 2)] {
                let mut bench = draws.bench(device);
                let largest = shapes * SHAPE;
                bench.renderer.borrow_mut().set_largest_buffer(largest);
                bench.run(&draws.commands.concat()).unwrap();
                assert_same(&format!("{shapes} shapes"), &bench, &expected, 0);
                let made = bench.renderer.borrow().compute_calls();
                assert_eq!(made, calls, "{shapes} shapes");
            }
        },
    );
}

#[test]
fn a_draw_that_is_larger_than_a_buffer_is_a_fault() {
    software_gpu::run(
        "compute_calls::a_draw_that_is_larger_than_a_buffer_is_a_fault",
        |device| {
            let draws = Draws::plain(1, 66);
            let mut bench = draws.bench(device);
            let largest = 22 * SHAPE - 1;
            bench.renderer.borrow_mut().set_largest_buffer(largest);
            let result = bench.run(&draws.commands.concat());
            let fault = Fault::Unsupported {
                device: "renderer",
                what: "a draw that is larger than a buffer of the GPU",
                value: 22 * SHAPE as u32,
            };
            assert_eq!(result, Err(fault));
        },
    );
}
