//! The renderer reads the positions of the triangles for draws that need the old colors.
//! See docs/design.md#old-colors

use crate::{
    bench::{
        Bench, LINE_STRIP, LINES, POINTS, RECTANGLES, TRIANGLE_FAN, TRIANGLE_STRIP, TRIANGLES,
    },
    geometry::Vertex,
    model::{DEPTH_CLAMP, Random, VERTICES, assert_same, deep_bench, draw, words},
    software_gpu,
    surfaces::net,
    transformation::random_view,
};
use sdl3::gpu::Device;

const ALPHA_BLENDING: [u32; 2] = [0x2100_0001, 0xDF00_0032];
/// All types of a draw that need a copy of the old colors.
const CHANGES: [&[u32]; 10] = [
    &ALPHA_BLENDING,
    // The new color + the old color, with dithering.
    &[
        0x2100_0001,
        0xDF00_00A2,
        0xE1FF_FFFF,
        0x2000_0001,
        0xE200_0F81,
    ],
    // The same addition in each format with 16 bits.
    &[0x2100_0001, 0xDF00_00A2, 0xE1FF_FFFF, 0xD200_0000],
    &[0x2100_0001, 0xDF00_0032, 0xD200_0001],
    &[0x2100_0001, 0xDF00_0032, 0xD200_0002],
    // The two subtractions, and the difference.
    &[0x2100_0001, 0xDF00_01A2, 0xE1FF_FFFF],
    &[0x2100_0001, 0xDF00_02A2, 0xE1FF_FFFF],
    &[0x2100_0001, 0xDF00_0500],
    // XOR.
    &[0x2800_0001, 0xE600_0006],
    // A stencil test that counts, and a write mask for single bits.
    &[0x2400_0001, 0xDCFF_0001, 0xDD04_0404, 0xE80F_3355],
];
const SHAPES: [u32; 9] = [
    POINTS,
    LINES,
    LINE_STRIP,
    TRIANGLES,
    TRIANGLE_STRIP,
    TRIANGLE_FAN,
    RECTANGLES,
    0x0500_0000,
    0x060F_0000,
];

/// The first bench reads the positions for each draw, and the second one never reads them.
fn benches(device: &Device) -> [Bench; 2] {
    [0, usize::MAX].map(|fewest| {
        let bench = deep_bench(device);
        bench.renderer.borrow_mut().set_fewest_to_read(fewest);
        bench
    })
}

fn render_passes(bench: &Bench) -> u64 {
    bench.renderer.borrow().render_passes()
}

fn triangles(random: &mut Random, count: u32) -> Vec<Vertex> {
    (0..count * 3).map(|_| random.vertex(1.0)).collect()
}

#[test]
fn the_positions_do_not_change_the_pixels() {
    software_gpu::run(
        "read_back::the_positions_do_not_change_the_pixels",
        |device| {
            for (number, shape) in (0..).zip(SHAPES) {
                for (seed, changes) in (number * 100 + 1..).zip(CHANGES) {
                    let mut random = Random(seed);
                    let culling = [0x1D00_0000 | random.below(2), 0x9B00_0000 | random.below(2)];
                    let depth = [0x2300_0000 | random.below(2), 0xDE00_0007];
                    let settings = [&culling[..], &depth, &[DEPTH_CLAMP, 0x3600_0303]].concat();
                    let commands = [&random_view(&mut random)[..], &settings, changes].concat();
                    let is_surface = !(POINTS..=RECTANGLES).contains(&shape);
                    let (vertices, command) = if is_surface {
                        (net(&mut random, (7, 4)), shape | 0x0407)
                    } else {
                        let vertices = (0..36).map(|_| random.vertex(1.5)).collect();
                        (vertices, shape | 36)
                    };
                    let [mut read, mut slow] = benches(device);
                    draw(&mut read, &commands, &vertices, command);
                    draw(&mut slow, &commands, &vertices, command);
                    assert_same(&format!("{shape:#x}, {changes:x?}"), &read, &slow, 0);
                }
            }
        },
    );
}

/// Flat triangles and models of different types wait together.
#[test]
fn waiting_draws_have_the_same_pixels() {
    software_gpu::run("read_back::waiting_draws_have_the_same_pixels", |device| {
        for seed in 1..=16 {
            let mut random = Random(seed);
            let view = random_view(&mut random);
            let mut list = vec![0x1008_0000];
            let [mut read, mut slow] = benches(device);
            for number in 0..8 {
                let count = random.below(6) + 1;
                let address = 0x2_0000 + number * 0x1000;
                let vertices = words(&triangles(&mut random, count), 0, false);
                read.store(0x0800_0000 + address, &vertices);
                slow.store(0x0800_0000 + address, &vertices);
                let changes = [&[0x2100_0000][..], &ALPHA_BLENDING][random.below(2) as usize];
                list.extend(changes);
                let through = random.below(4) / 3;
                list.extend([
                    0x1200_019F | through << 23,
                    0x0100_0000 | address,
                    TRIANGLES | (count * 3),
                ]);
            }
            for bench in [&mut read, &mut slow] {
                bench.run(&view).unwrap();
                bench.run(&list).unwrap();
            }
            assert_same(&format!("seed {seed}"), &read, &slow, 0);
        }
    });
}

/// A net has no overlap, so its triangles need one copy.
#[test]
fn a_net_with_blending_needs_one_render_pass() {
    software_gpu::run(
        "read_back::a_net_with_blending_needs_one_render_pass",
        |device| {
            let side = |at: u32| f32::from(at as u16) / 8.0 - 1.0;
            let corner = |x: u32, y: u32| Vertex {
                position: [side(x), side(y), 0.0],
                ..Vertex::default()
            };
            let squares = (0..16).flat_map(|y| (0..16).map(move |x| (x, y)));
            let vertices: Vec<Vertex> = squares
                .flat_map(|(x, y)| {
                    let [right, below] = [corner(x + 1, y), corner(x, y + 1)];
                    [
                        corner(x, y),
                        right,
                        below,
                        right,
                        below,
                        corner(x + 1, y + 1),
                    ]
                })
                .collect();
            let mut bench = deep_bench(device);
            let commands = [&crate::model::identity()[..], &ALPHA_BLENDING].concat();
            let before = render_passes(&bench);
            draw(&mut bench, &commands, &vertices, TRIANGLES | 1536);
            assert_eq!(render_passes(&bench) - before, 1);
            assert_eq!(bench.renderer.borrow().waits(), 1);
        },
    );
}

/// If the CPU does not know the positions, each draw can have pixels in the full area.
#[test]
fn models_share_a_render_pass_if_the_cpu_knows_that_they_are_apart() {
    software_gpu::run(
        "read_back::models_share_a_render_pass_if_the_cpu_knows_that_they_are_apart",
        |device| {
            let triangle = |x: f32| {
                [[x, 0.0], [x + 0.5, 0.0], [x, 0.5]].map(|[x, y]| Vertex {
                    position: [x, y, 0.0],
                    ..Vertex::default()
                })
            };
            let one = [0x0120_0000, TRIANGLES | 3];
            let next = [TRIANGLES | 3];
            for (second, passes) in [(-0.75, [1, 2]), (0.25, [2, 2])] {
                let vertices = [triangle(0.0), triangle(second)].concat();
                let benches = benches(device).map(|mut bench| {
                    bench.store(VERTICES, &words(&vertices, 0, false));
                    bench.run(&crate::model::identity()).unwrap();
                    let before = render_passes(&bench);
                    let commands = [&[0x1008_0000][..], &ALPHA_BLENDING, &one, &next].concat();
                    bench.run(&commands).unwrap();
                    (render_passes(&bench) - before, bench)
                });
                assert_eq!([0, 1].map(|it| benches[it].0), passes, "at {second}");
                assert_same(&format!("at {second}"), &benches[0].1, &benches[1].1, 0);
            }
        },
    );
}

/// The CPU knows the pixels of the rectangle, but not those of the model before it.
#[test]
fn a_flat_draw_sees_a_model_with_unknown_positions() {
    software_gpu::run(
        "read_back::a_flat_draw_sees_a_model_with_unknown_positions",
        |device| {
            // A triangle in each of the four quarters, and a rectangle of two pixels in it.
            for (x, y) in [(-1.0, -1.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 0.0)] {
                let corners = [[x, y], [x + 1.0, y], [x, y + 1.0]];
                let triangle = corners.map(|[x, y]| Vertex {
                    position: [x, y, 0.0],
                    ..Vertex::default()
                });
                let [read, slow] = benches(device).map(|mut bench| {
                    bench.store(VERTICES, &words(&triangle, 0, false));
                    let place = |at: f32| (at * 8.0 + 10.0) as u32;
                    let [left, top] = [place(x), place(y)];
                    let rectangle = [
                        [0, 0x80FF_FFFF, left | top << 16, 0],
                        [0, 0x80FF_FFFF, (left + 2) | (top + 2) << 16, 0],
                    ];
                    bench.store(0x0802_0000, rectangle.as_flattened());
                    bench.run(&crate::model::identity()).unwrap();
                    let model = [0x1008_0000, 0x0120_0000, TRIANGLES | 3];
                    let flat = [0x1280_011E, 0x0102_0000, RECTANGLES | 2];
                    let before = render_passes(&bench);
                    let commands = [&ALPHA_BLENDING[..], &model, &flat].concat();
                    bench.run(&commands).unwrap();
                    assert_eq!(render_passes(&bench) - before, 2, "at {x}, {y}");
                    bench
                });
                assert_same(&format!("at {x}, {y}"), &read, &slow, 0);
            }
        },
    );
}

/// A wait has a cost, so the renderer waits only for many triangles that need a copy.
#[test]
fn draws_without_a_need_do_not_wait() {
    software_gpu::run("read_back::draws_without_a_need_do_not_wait", |device| {
        let one = [0x0120_0000, TRIANGLES | 3];
        let many = [0x0120_0000, TRIANGLES | 300];
        let opaque = [0x2100_0000];
        let cases = [
            ("one triangle", [&ALPHA_BLENDING[..], &one].concat(), 0),
            ("no blending", [&opaque[..], &many].concat(), 0),
            ("many triangles", [&ALPHA_BLENDING[..], &many].concat(), 1),
            (
                "many draws",
                [&ALPHA_BLENDING[..], &many, &many, &opaque, &many].concat(),
                1,
            ),
            (
                "many small draws",
                [&ALPHA_BLENDING[..], &one.repeat(100)].concat(),
                1,
            ),
        ];
        for (name, commands, waits) in cases {
            let mut bench = deep_bench(device);
            bench.run(&crate::model::identity()).unwrap();
            let vertices = words(&triangles(&mut Random(1), 100), 0, false);
            bench.store(VERTICES, &vertices);
            let commands = [&[0x1008_0000][..], &commands].concat();
            bench.run(&commands).unwrap();
            assert_eq!(bench.renderer.borrow().waits(), waits, "{name}");
        }
    });
}

/// The buffer also has triangles without an area for the shapes that are not cut.
#[test]
fn the_copy_has_only_the_area_of_the_triangles() {
    software_gpu::run(
        "read_back::the_copy_has_only_the_area_of_the_triangles",
        |device| {
            // The pixels from (12, 12) to (15, 15).
            let corner = |[x, y]: [f32; 2]| Vertex {
                position: [x, y, 0.0],
                ..Vertex::default()
            };
            let triangle = [[0.5, 0.5], [1.0, 0.5], [0.5, 1.0]].map(corner);
            let mut bench = deep_bench(device);
            let commands = [&crate::model::identity()[..], &ALPHA_BLENDING].concat();
            draw(&mut bench, &commands, &triangle.repeat(10), TRIANGLES | 30);
            // The triangles are at the same place, so each one needs its own copy.
            assert_eq!(bench.renderer.borrow().copied_pixels(), 10 * 16);
        },
    );
}
