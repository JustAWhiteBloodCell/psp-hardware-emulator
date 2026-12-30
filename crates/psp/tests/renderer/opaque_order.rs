//! Opaque and transparent draws in one list. A transparent draw must see the opaque ones before it.
//! See docs/design.md#shared-passes

use crate::{
    bench::{Bench, RECTANGLES, SIDE, TRIANGLES},
    model::{Random, THROUGH_TYPE, VERTEX_TYPE, VERTICES, assert_same, deep_bench, identity},
    software_gpu,
};
use sdl3::gpu::Device;

const BLENDING: [u32; 2] = [0x2100_0001, 0xDF00_0032];
const VERTEX_ADDRESS: [u32; 2] = [0x1008_0000, 0x0100_0000 | VERTICES & 0xFF_FFFF];
const OPAQUE: u32 = 0xFF20_90D0;
const TRANSPARENT: u32 = 0x60F0_4010;

/// Commands with a draw, and the words of its vertices.
type Step = (Vec<u32>, Vec<u32>);

/// Draws all steps in one list or in one list for each step. Also gives the number of the passes.
fn picture(device: &Device, settings: &[u32], steps: &[Step], is_one_list: bool) -> (Bench, u64) {
    let mut bench = deep_bench(device);
    bench
        .run(&[&identity()[..], &BLENDING, settings].concat())
        .unwrap();
    let words: Vec<u32> = steps.iter().flat_map(|(_, words)| words).copied().collect();
    bench.store(VERTICES, &words);
    bench.run(&VERTEX_ADDRESS).unwrap();
    let before = bench.renderer.borrow().render_passes();
    let lists = steps.iter().map(|(commands, _)| commands);
    if is_one_list {
        let all: Vec<u32> = lists.flatten().copied().collect();
        bench.run(&all).unwrap();
    } else {
        for list in lists {
            bench.run(list).unwrap();
        }
    }
    bench.write_all();
    let passes = bench.renderer.borrow().render_passes() - before;
    (bench, passes)
}

fn vertex(position: [f32; 3], color: u32) -> [u32; 6] {
    let [x, y, depth] = position.map(f32::to_bits);
    [0, 0, color, x, y, depth]
}

fn square(color: u32, corners: [[f32; 2]; 2], depth: f32) -> Step {
    let words = corners.map(|[x, y]| vertex([x, y, depth], color));
    (vec![THROUGH_TYPE, RECTANGLES | 2], words.concat())
}

#[test]
fn only_a_transparent_draw_after_an_opaque_one_needs_a_new_pass() {
    software_gpu::run(
        "opaque_order::only_a_transparent_draw_after_an_opaque_one_needs_a_new_pass",
        |device| {
            let first = [[1.0, 1.0], [9.0, 9.0]];
            let second = [[5.0, 5.0], [14.0, 14.0]];
            let beside = [[10.0, 1.0], [14.0, 4.0]];
            // A nearer pixel has a larger depth, so the depth test refuses a part of a far square.
            let (far, near) = (10.0, 20.0);
            let cases = [
                (
                    "opaque on transparent",
                    (TRANSPARENT, OPAQUE),
                    second,
                    near,
                    1,
                ),
                (
                    "a part of an opaque one",
                    (TRANSPARENT, OPAQUE),
                    second,
                    far,
                    1,
                ),
                ("opaque on opaque", (OPAQUE, OPAQUE), second, near, 1),
                (
                    "transparent on opaque",
                    (OPAQUE, TRANSPARENT),
                    second,
                    near,
                    2,
                ),
                (
                    "a part of a transparent one",
                    (OPAQUE, TRANSPARENT),
                    second,
                    far,
                    2,
                ),
                (
                    "transparent beside opaque",
                    (OPAQUE, TRANSPARENT),
                    beside,
                    near,
                    1,
                ),
            ];
            for (name, colors, place, depth, expected) in cases {
                let steps = [
                    square(colors.0, first, 15.0),
                    square(colors.1, place, depth),
                ];
                let (one, passes) = picture(device, &[], &steps, true);
                assert_same(name, &one, &picture(device, &[], &steps, false).0, 0);
                assert_eq!(passes, expected, "{name}");
            }
        },
    );
}

/// With a transformation, the CPU does not know the places of an opaque draw.
fn random_step(random: &mut Random) -> Step {
    let is_through = random.below(2) == 1;
    let is_opaque = random.below(3) > 0;
    let count = 3 * (1 + random.below(6));
    let vertices = (0..count).flat_map(|_| {
        let place = [(); 3].map(|()| random.float(1.0));
        let on_screen = |value: f32| (value + 1.0) * f32::from(SIDE as u16) / 2.0;
        let position = if is_through {
            [
                on_screen(place[0]),
                on_screen(place[1]),
                (place[2] + 1.0) * 30_000.0,
            ]
        } else {
            place
        };
        let color = random.next() | if is_opaque { 0xFF00_0000 } else { 0 };
        vertex(position, color)
    });
    let words = vertices.collect();
    let commands = vec![
        if is_through {
            THROUGH_TYPE
        } else {
            VERTEX_TYPE
        },
        // The depth test, its comparison and the write of the depth.
        0x2300_0000 | random.below(2),
        0xDE00_0000 | (1 + random.below(7)),
        0xE700_0000 | random.below(2),
        TRIANGLES | count,
    ];
    (commands, words)
}

#[test]
fn one_list_with_opaque_draws_gives_the_same_pixels_as_many_lists() {
    software_gpu::run(
        "opaque_order::one_list_with_opaque_draws_gives_the_same_pixels_as_many_lists",
        |device| {
            for seed in 1..=24 {
                let mut random = Random(seed);
                // The format of the color buffer, and dithering with numbers below and above 0.
                let settings = [
                    0xD200_0000 | (seed % 4),
                    0x2000_0000 | (seed / 4 % 2),
                    0xE200_3DC1,
                    0xE300_1F2E,
                ];
                let steps: Vec<Step> = (0..60).map(|_| random_step(&mut random)).collect();
                let (one, passes) = picture(device, &settings, &steps, true);
                let (many, more_passes) = picture(device, &settings, &steps, false);
                assert_same(&format!("seed {seed}"), &one, &many, 0);
                assert!(passes < more_passes, "seed {seed}: {passes}, {more_passes}");
            }
        },
    );
}
