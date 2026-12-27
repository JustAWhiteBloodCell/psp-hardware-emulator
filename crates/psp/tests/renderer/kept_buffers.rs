//! The buffers of the renderer stay for the next frames. See docs/design.md#kept-buffers

use crate::{
    bench::{Bench, FORMAT_8888, OLD, SIDE, TARGET, TRIANGLES},
    bones::{bones, set_weights, weighted},
    model::{DEPTHS, Random, assert_same, deep_bench, draw, identity},
    software_gpu, surfaces,
};

const ALPHA_BLENDING: [u32; 2] = [0x2100_0001, 0xDF00_0032];
/// A curve with 7 x 4 points.
const SURFACE: u32 = 0x0500_0407;
const DIVISIONS: u32 = 0x3600_0303;

/// Draws a surface and triangles with bones, so the renderer uses each of its buffers. Both have their
/// own list, and the memory gets the pixels after it.
fn draw_frame(bench: &mut Bench, seed: u32, count: u32) {
    let mut random = Random(seed);
    let mut net = surfaces::net(&mut random, (7, 4));
    set_weights(&mut net, &mut random, 2);
    let mut vertices: Vec<_> = (0..count).map(|_| random.vertex(1.0)).collect();
    set_weights(&mut vertices, &mut random, 2);
    let settings = [weighted(2), DIVISIONS, FORMAT_8888];
    let commands = [
        &identity()[..],
        &bones(&mut random, 2),
        &settings,
        &ALPHA_BLENDING,
    ]
    .concat();
    draw(bench, &commands, &net, SURFACE);
    draw(bench, &commands, &vertices, TRIANGLES | count);
}

#[test]
fn similar_frames_need_no_new_buffer() {
    software_gpu::run(
        "kept_buffers::similar_frames_need_no_new_buffer",
        |device| {
            let mut bench = deep_bench(device);
            let new_buffers = |bench: &Bench| bench.renderer.borrow().new_buffers();
            draw_frame(&mut bench, 1, 300);
            let first = new_buffers(&bench);
            for (seed, count) in (2..).zip([300, 30, 3, 270, 300]) {
                draw_frame(&mut bench, seed, count);
                assert_eq!(new_buffers(&bench), first, "seed {seed}");
            }
        },
    );
}

/// The old data of a buffer must not have an effect, also if the new data is shorter.
#[test]
fn a_frame_does_not_see_the_data_of_the_frames_before() {
    software_gpu::run(
        "kept_buffers::a_frame_does_not_see_the_data_of_the_frames_before",
        |device| {
            let mut kept = deep_bench(device);
            for (seed, count) in (1..).zip([300, 3, 150, 30, 600, 60, 9]) {
                kept.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                kept.store(DEPTHS, &[0; (SIDE * SIDE / 2) as usize]);
                draw_frame(&mut kept, seed, count);
                let mut new = deep_bench(device);
                draw_frame(&mut new, seed, count);
                assert_same(&format!("seed {seed}"), &kept, &new, 0);
            }
        },
    );
}
