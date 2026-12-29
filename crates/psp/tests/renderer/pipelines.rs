//! The scenes of a test share their pipelines. These tests also use renderers with their own ones.
//! See docs/design.md#shared-pipelines

use crate::{
    bench::{Bench, TRIANGLES, shared_programs},
    geometry::Vertex,
    model::{Random, VERTICES, assert_same, deep_bench, draw, identity, with_depths, words},
    software_gpu,
};
use psp::renderer::Pipelines;
use sdl3::gpu::Device;

const CORNERS: u32 = 36;
/// Each scene needs a pipeline that no other scene has. `deep_bench` accepts a depth that is larger
/// or equal, and it writes the depth.
const SCENES: [(&str, &[u32]); 9] = [
    ("no change", &[]),
    ("no red", &[0xE800_00FF]),
    ("no alpha and no blue", &[0xE8FF_0000, 0xE900_00FF]),
    ("one direction", &[0x1D00_0001, 0x9B00_0000]),
    ("the other direction", &[0x1D00_0001, 0x9B00_0001]),
    ("no depth test", &[0x2300_0000]),
    ("a smaller depth", &[0xDE00_0004]),
    ("the depth stays", &[0xE700_0001]),
    ("an addition", &[0x2100_0001, 0xDF00_00A2, 0xE1FF_FFFF]),
];

fn own_bench(device: &Device) -> (Bench, Pipelines) {
    let (geometry, _) = shared_programs(device);
    let pipelines = Pipelines::new(device).unwrap();
    let bench = Bench::with_programs(device, geometry, pipelines.clone());
    (with_depths(bench), pipelines)
}

fn vertices(seed: u32) -> Vec<Vertex> {
    let mut random = Random(seed);
    (0..CORNERS).map(|_| random.vertex(1.2)).collect()
}

fn draw_scene(bench: &mut Bench, changes: &[u32], seed: u32) {
    let commands = [&identity()[..], changes].concat();
    draw(bench, &commands, &vertices(seed), TRIANGLES | CORNERS);
}

#[test]
fn renderers_that_share_pipelines_make_each_one_time() {
    software_gpu::run(
        "pipelines::renderers_that_share_pipelines_make_each_one_time",
        |device| {
            let (_, pipelines) = shared_programs(device);
            for round in 0..2 {
                for (number, (name, changes)) in SCENES.into_iter().enumerate() {
                    draw_scene(&mut deep_bench(device), changes, 1);
                    let expected = if round == 0 { number + 1 } else { SCENES.len() };
                    assert_eq!(pipelines.count(), expected, "round {round}: {name}");
                }
            }
        },
    );
}

/// Each renderer makes its pipelines again, and it releases them at its end.
#[test]
fn own_pipelines_give_the_same_pixels_as_shared_ones() {
    software_gpu::run(
        "pipelines::own_pipelines_give_the_same_pixels_as_shared_ones",
        |device| {
            for seed in 1..=3 {
                for (name, changes) in SCENES {
                    let (mut own, pipelines) = own_bench(device);
                    let mut shared = deep_bench(device);
                    draw_scene(&mut own, changes, seed);
                    draw_scene(&mut shared, changes, seed);
                    assert_eq!(pipelines.count(), 1);
                    assert_same(&format!("{name}, seed {seed}"), &own, &shared, 0);
                }
            }
        },
    );
}

/// The GPU has draws of a renderer when it ends, and nothing waits for them.
#[test]
fn a_renderer_can_end_before_its_draws_are_complete() {
    software_gpu::run(
        "pipelines::a_renderer_can_end_before_its_draws_are_complete",
        |device| {
            for (seed, (name, changes)) in (1..).zip(SCENES) {
                let (mut own, pipelines) = own_bench(device);
                own.run(&[&identity()[..], changes].concat()).unwrap();
                own.store(VERTICES, &words(&vertices(seed), 0, false));
                // The buffer has space for one draw, so each draw starts the one before it.
                let largest = CORNERS as usize / 3 * 2 * 3 * (76 + 8);
                own.renderer.borrow_mut().set_largest_buffer(largest);
                let one = [0x1008_0000, 0x0120_0000, TRIANGLES | CORNERS];
                for _ in 0..20 {
                    own.run_without_a_reader(&one).unwrap();
                }
                assert!(own.renderer.borrow().render_passes() >= 19, "{name}");
                drop((own, pipelines));

                let (mut next, _) = own_bench(device);
                let mut shared = deep_bench(device);
                draw_scene(&mut next, changes, seed);
                draw_scene(&mut shared, changes, seed);
                assert_same(name, &next, &shared, 0);
            }
        },
    );
}
