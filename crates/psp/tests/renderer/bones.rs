//! Vertices with bones, compared with the reference in `geometry`.

use crate::{
    bench::{FORMAT_8888, SMOOTH, TRIANGLES},
    geometry::{Vertex, transform},
    light::lights,
    model::{
        Random, TYPE_WITH_NORMAL, assert_same, deep_bench, draw, draw_reference, fit, identity,
        matrix,
    },
    software_gpu, surfaces, transformation,
};
use psp_core::graphics_engine::renderer::{Surface, SurfaceKind};

const BONE: u32 = 0x2A;
const DIVISIONS: u32 = 0x3600_0303;

/// The vertex type with a normal and weights in floating point.
pub fn weighted(count: u32) -> u32 {
    TYPE_WITH_NORMAL | 3 << 9 | (count - 1) << 14
}

/// Eight matrices that turn and move. If there are four bones, two of them move far
/// away and back.
pub fn bones(random: &mut Random, count: u32) -> Vec<u32> {
    let mut values = Vec::new();
    for bone in 0..8 {
        let far = match (count, bone) {
            (4.., 2) => 300.0,
            (4.., 3) => -300.0,
            _ => 0.0,
        };
        let turn = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, far, 0.0, 0.0];
        values.extend(turn.map(|value| fit(value + random.float(0.5))));
    }
    matrix(BONE, &values)
}

/// The sum of the weights is near 1, and one of them can be 0.
pub fn set_weights(vertices: &mut [Vertex], random: &mut Random, count: u32) {
    let share = 1.0 / f32::from(count as u16);
    for vertex in vertices {
        let weights = vertex.weights.iter_mut().take(count as usize);
        for weight in weights {
            *weight = if random.below(6) == 0 {
                0.0
            } else {
                fit(share + random.float(share / 64.0))
            };
        }
    }
}

#[test]
fn vertices_with_bones_have_the_pixels_of_the_reference() {
    software_gpu::run(
        "bones::vertices_with_bones_have_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=40 {
                let mut random = Random(seed);
                let count = seed % 8 + 1;
                let mut commands = transformation::random_view(&mut random);
                // The light shows the normals.
                if seed % 2 == 0 {
                    commands = [identity(), lights(&mut random)].concat();
                }
                commands.extend(bones(&mut random, count));
                commands.extend([weighted(count), FORMAT_8888, SMOOTH & !1]);
                let mut vertices: Vec<Vertex> = (0..60).map(|_| random.vertex(1.0)).collect();
                for vertex in &mut vertices {
                    vertex.normal = std::array::from_fn(|_| random.float(1.0));
                }
                set_weights(&mut vertices, &mut random, count);
                let mut bench = deep_bench(device);
                draw(&mut bench, &commands, &vertices, TRIANGLES | 60);
                let expected = draw_reference(device, &commands, |state| {
                    let triangles = vertices.as_chunks().0.iter();
                    triangles
                        .map(|corners: &[Vertex; 3]| {
                            corners.each_ref().map(|v| transform(v, state))
                        })
                        .collect()
                });
                assert_same(&format!("seed {seed}"), &bench, &expected, 0);
            }
        },
    );
}

/// The bones change the control points, and not the vertices of the surface.
#[test]
fn a_surface_with_bones_has_the_pixels_of_the_reference() {
    software_gpu::run(
        "bones::a_surface_with_bones_has_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=8 {
                let mut random = Random(seed);
                let points = (7, 4);
                let mut net = surfaces::net(&mut random, points);
                set_weights(&mut net, &mut random, 2);
                let commands = [
                    identity(),
                    bones(&mut random, 2),
                    vec![weighted(2), DIVISIONS, FORMAT_8888],
                ]
                .concat();
                let kind = SurfaceKind::Bezier;
                let surface = Surface { kind, points };
                surfaces::compare(device, &format!("seed {seed}"), &commands, surface, &net);
            }
        },
    );
}

/// The draws share the buffers, and only the second one has bones.
#[test]
fn a_draw_with_bones_does_not_change_the_other_draws() {
    software_gpu::run(
        "bones::a_draw_with_bones_does_not_change_the_other_draws",
        |device| {
            let mut random = Random(1);
            let bones = bones(&mut random, 5);
            let mut together = deep_bench(device);
            let mut alone = deep_bench(device);
            let start = [&identity()[..], &bones, &[FORMAT_8888]].concat();
            alone.run(&start).unwrap();
            let mut list = start;
            for (number, count) in [0, 3, 0, 5].into_iter().enumerate() {
                let mut vertices: Vec<Vertex> = (0..12).map(|_| random.vertex(1.0)).collect();
                set_weights(&mut vertices, &mut random, count.max(1));
                let kind = if count == 0 {
                    TYPE_WITH_NORMAL
                } else {
                    weighted(count)
                };
                let at = crate::model::VERTICES + number as u32 * 0x1_0000;
                let words = crate::model::words(&vertices, count as usize, true);
                let draw = [
                    kind,
                    0x1000_0000 | (at >> 24) << 16,
                    0x0100_0000 | at & 0xFF_FFFF,
                    TRIANGLES | 12,
                ];
                together.store(at, &words);
                alone.store(at, &words);
                alone.run(&draw).unwrap();
                list.extend(draw);
            }
            together.run(&list).unwrap();
            assert_same("four draws", &together, &alone, 0);
        },
    );
}
