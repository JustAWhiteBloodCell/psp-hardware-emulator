//! A buffer stays on the GPU until something needs its area. The reference writes all pixels to the
//! memory after each list. See docs/design.md#closed-graphics-memory

use crate::{
    bench::{Bench, FORMAT_8888, RECTANGLES, TARGET, TRIANGLES, scissor_end},
    model::{DEPTHS, Random, VERTICES, deep_bench, identity, words},
    software_gpu,
};
use psp_core::{address::PhysAddr, graphics_engine::renderer::Renderer as _};
use sdl3::gpu::Device;

const ALPHA_BLENDING: [u32; 2] = [0x2100_0001, 0xDF00_0032];
const DRAW_MODEL: [u32; 3] = [0x1008_0000, 0x0120_0000, TRIANGLES | 90];
/// The start of the first texture level, for a texture of 16 x 16 texels.
const TEXTURE: u32 = 0xA000_0000;
const COLORS: u32 = 0x9C00_0000;
const COLOR_STRIDE: u32 = 0x9D00_0000;
const DEPTH_BUFFER: u32 = 0x9E00_0000;
const DEPTH_STRIDE: u32 = 0x9F00_0000;
const FORMAT_565: u32 = 0xD200_0000;
const SECOND: u32 = TARGET + 0x4000;
const MAIN_RAM: u32 = 0x0840_0000;

/// These come after the first list, which draws the model.
type Change = fn(&mut Bench);

const CHANGES: [(&str, Change); 23] = [
    ("no change", |_| {}),
    ("a read of a color", |bench| read(bench, TARGET + 0x80)),
    ("a read of a depth", |bench| read(bench, DEPTHS + 0x40)),
    ("a write of a color", |bench| write(bench, TARGET + 0x224)),
    ("a write of a depth", |bench| write(bench, DEPTHS + 0x114)),
    ("a write after the colors", |bench| {
        write(bench, TARGET + 0x400);
    }),
    ("a copy from the colors", |bench| {
        copy(bench, TARGET, MAIN_RAM);
    }),
    ("a copy to the colors", |bench| {
        copy(bench, MAIN_RAM, TARGET + 0x100);
    }),
    ("a copy to the depths", |bench| copy(bench, TARGET, DEPTHS)),
    ("a texture from the colors", |bench| {
        draw_texture(bench, TARGET);
    }),
    ("a texture from the depths", |bench| {
        draw_texture(bench, DEPTHS);
    }),
    ("a second color buffer", |bench| {
        draw_with(bench, &[COLORS | SECOND & 0xFF_FFFF]);
    }),
    ("a second depth buffer", |bench| {
        draw_with(bench, &[DEPTH_BUFFER | SECOND & 0xFF_FFFF]);
    }),
    ("a buffer in the first one", |bench| {
        draw_with(bench, &[COLORS | (TARGET + 0x80) & 0xFF_FFFF]);
    }),
    ("a different format", |bench| {
        draw_with(bench, &[FORMAT_565]);
    }),
    ("a different stride", |bench| {
        draw_with(bench, &[COLOR_STRIDE | 32, DEPTH_STRIDE | 0x4_0020]);
    }),
    ("a smaller area and then a larger one", |bench| {
        draw_with(bench, &[scissor_end(7, 4)]);
        draw_with(bench, &[scissor_end(11, 9)]);
    }),
    ("the depths in the colors", |bench| {
        draw_with(bench, &[DEPTH_BUFFER | (TARGET + 0x200) & 0xFF_FFFF]);
        read(bench, TARGET);
    }),
    ("the depths move out of the colors", |bench| {
        let first = DEPTH_BUFFER | (TARGET + 0x200) & 0xFF_FFFF;
        draw_with(bench, &[first]);
        draw_with(bench, &[DEPTH_BUFFER | SECOND & 0xFF_FFFF]);
        read(bench, TARGET);
    }),
    ("two color buffers with the same depths", |bench| {
        for colors in [SECOND, TARGET, SECOND] {
            draw_with(bench, &[COLORS | colors & 0xFF_FFFF]);
        }
    }),
    ("a second color buffer with a smaller size", |bench| {
        let end = scissor_end(15, 7);
        draw_with(bench, &[COLORS | SECOND & 0xFF_FFFF, end]);
    }),
    ("a second color buffer in the depths", |bench| {
        draw_with(bench, &[COLORS | (DEPTHS + 0x100) & 0xFF_FFFF]);
        draw_with(bench, &[COLORS | TARGET & 0xFF_FFFF]);
    }),
    ("a reset", Bench::reset),
];

fn read(bench: &mut Bench, at: u32) {
    bench.memory.read::<4>(PhysAddr(at)).unwrap();
}

fn write(bench: &mut Bench, at: u32) {
    bench.store(at, &[0x1234_5678]);
}

/// Copies 16 x 4 pixels of 32 bits.
fn copy(bench: &mut Bench, source: u32, destination: u32) {
    let high = |command: u32, at: u32| command << 24 | (at >> 24) << 16 | 0x10;
    let commands = [
        0xB200_0000 | source & 0xFF_FFFF,
        high(0xB3, source),
        0xB400_0000 | destination & 0xFF_FFFF,
        high(0xB5, destination),
        0xEB00_0000,
        0xEC00_0000,
        0xEE00_0C0F,
        0xEA00_0001,
    ];
    bench.run_without_a_reader(&commands).unwrap();
}

/// Draws into the second buffer, and then the target is the first one again.
fn draw_texture(bench: &mut Bench, from: u32) {
    bench.store_textured(&[(0, 0, (0, 0, 7)), (16, 16, (16, 16, 7))]);
    let commands = [
        0x1E00_0001,
        0xC300_0003,
        0xC200_0000,
        TEXTURE | from & 0xFF_FFFF,
        0xA804_0010,
        0xB800_0404,
        0xC900_0003,
        COLORS | SECOND & 0xFF_FFFF,
        0x1280_011E,
        0x1008_0000,
        0x0100_2000,
        0x2100_0000,
        RECTANGLES | 2,
        0x1E00_0000,
        COLORS | TARGET & 0xFF_FFFF,
    ];
    bench.run_without_a_reader(&commands).unwrap();
}

/// Triangles that need the old colors and the old depths.
fn draw_with(bench: &mut Bench, settings: &[u32]) {
    let commands = [&identity()[..], &ALPHA_BLENDING, settings, &DRAW_MODEL].concat();
    bench.run_without_a_reader(&commands).unwrap();
}

/// The second bench is the reference.
fn benches(device: &Device, seed: u32) -> [Bench; 2] {
    [false, true].map(|writes_all| {
        let mut bench = deep_bench(device);
        let mut random = Random(seed);
        let vertices: Vec<_> = (0..90).map(|_| random.vertex(1.0)).collect();
        bench.store(VERTICES, &words(&vertices, 0, false));
        let old: Vec<u32> = (0..0x3000).map(|_| random.next()).collect();
        bench.store(TARGET, &old);
        bench.store(MAIN_RAM, &old[..64]);
        bench.writes_all = writes_all;
        bench
    })
}

fn assert_same_state(name: &str, [kept, reference]: [Bench; 2]) {
    let [kept, reference] = [kept, reference].map(|mut bench| bench.save());
    assert_eq!(kept.len(), reference.len(), "{name}");
    let different = kept.iter().zip(&reference).filter(|(a, b)| a != b).count();
    assert_eq!(different, 0, "{name}");
}

#[test]
fn each_change_gives_the_same_bytes() {
    software_gpu::run("kept_targets::each_change_gives_the_same_bytes", |device| {
        for (name, change) in CHANGES {
            for draws_again in [false, true] {
                let mut benches = benches(device, 7);
                for bench in &mut benches {
                    draw_with(bench, &[]);
                    change(bench);
                    if draws_again {
                        draw_with(bench, &[]);
                    }
                }
                assert_same_state(name, benches);
            }
        }
    });
}

/// The lines have 16 pixels and the stride is 32, so a program can put its data between two lines.
#[test]
fn a_write_between_two_lines_stays() {
    software_gpu::run("kept_targets::a_write_between_two_lines_stays", |device| {
        let strides = [COLOR_STRIDE | 32, DEPTH_STRIDE | 0x4_0020];
        for between in [TARGET + 20 * 4, DEPTHS + 0x1000 + 20 * 2] {
            let mut benches = benches(device, 9);
            for bench in &mut benches {
                let depths = DEPTH_BUFFER | (DEPTHS + 0x1000) & 0xFF_FFFF;
                draw_with(bench, &[&strides[..], &[depths]].concat());
                write(bench, between);
                draw_with(bench, &[]);
                let bytes = bench.memory.read(PhysAddr(between));
                assert_eq!(bytes, Ok(0x1234_5678_u32.to_le_bytes()), "{between:#x}");
            }
            assert_same_state("between two lines", benches);
        }
    });
}

fn counts(bench: &Bench) -> [u64; 3] {
    let renderer = bench.renderer.borrow();
    let uploads = renderer.target_uploads();
    [
        uploads,
        renderer.target_write_backs(),
        renderer.render_passes(),
    ]
}

/// A write-back is a wait for the GPU, so a reader must not cause one without a reason.
#[test]
fn an_access_beside_the_buffers_writes_nothing() {
    software_gpu::run(
        "kept_targets::an_access_beside_the_buffers_writes_nothing",
        |device| {
            let [mut bench, _] = benches(device, 7);
            draw_with(&mut bench, &[]);
            let before = counts(&bench);
            for at in [TARGET - 4, TARGET + 0x400, DEPTHS - 4, DEPTHS + 0x200] {
                read(&mut bench, at);
                write(&mut bench, at);
            }
            draw_with(&mut bench, &[]);
            assert_eq!(counts(&bench), before);
        },
    );
}

/// The pixels of one buffer are not a reason to write the other one.
#[test]
fn a_reader_of_the_colors_leaves_the_depths_on_the_gpu() {
    software_gpu::run(
        "kept_targets::a_reader_of_the_colors_leaves_the_depths_on_the_gpu",
        |device| {
            let [mut bench, _] = benches(device, 7);
            draw_with(&mut bench, &[]);
            let [uploads, write_backs, _] = counts(&bench);
            read(&mut bench, TARGET);
            read(&mut bench, TARGET + 0x3FC);
            assert_eq!(counts(&bench)[..2], [uploads, write_backs + 1]);
            read(&mut bench, DEPTHS);
            assert_eq!(counts(&bench)[..2], [uploads, write_backs + 2]);
        },
    );
}

/// Many programs draw into two color buffers and use the same depths for both.
#[test]
fn the_depths_stay_while_the_color_buffer_changes() {
    software_gpu::run(
        "kept_targets::the_depths_stay_while_the_color_buffer_changes",
        |device| {
            let [mut bench, _] = benches(device, 7);
            draw_with(&mut bench, &[]);
            let [uploads, write_backs, _] = counts(&bench);
            draw_with(&mut bench, &[COLORS | SECOND & 0xFF_FFFF]);
            assert_eq!(counts(&bench)[..2], [uploads + 1, write_backs + 1]);
            read(&mut bench, DEPTHS);
            assert_eq!(counts(&bench)[..2], [uploads + 1, write_backs + 2]);
        },
    );
}

/// The engine asks for complete areas, so this test asks the renderer directly.
#[test]
fn each_byte_of_a_target_belongs_to_it() {
    software_gpu::run(
        "kept_targets::each_byte_of_a_target_belongs_to_it",
        |device| {
            let bytes = [
                (TARGET - 1, 0),
                (TARGET, 1),
                (TARGET + 0x3FF, 1),
                (TARGET + 0x400, 0),
                (DEPTHS - 1, 0),
                (DEPTHS, 1),
                (DEPTHS + 0x1FF, 1),
                (DEPTHS + 0x200, 0),
            ];
            for (at, expected) in bytes {
                let [mut bench, _] = benches(device, 7);
                draw_with(&mut bench, &[]);
                let before = counts(&bench)[1];
                bench.memory.uncover().unwrap();
                let area = at.into()..u64::from(at) + 1;
                let mut renderer = bench.renderer.borrow_mut();
                renderer.write_back(&area, &mut bench.memory).unwrap();
                let write_backs = renderer.target_write_backs() - before;
                assert_eq!(write_backs, expected, "{at:#x}");
            }
        },
    );
}

/// Buffers at near addresses, so many of them have common bytes.
fn random_step(random: &mut Random) -> impl Fn(&mut Bench) + use<> {
    let near = TARGET + random.below(24) * 0x100;
    let (kind, value) = (random.below(8), random.next());
    let depths = TARGET + random.below(24) * 0x100;
    let strides = [16, 32].map(|_| 16 << random.below(2));
    let format = [FORMAT_565, FORMAT_8888][random.below(2) as usize];
    let end = scissor_end(random.below(16), random.below(16));
    move |bench| match kind {
        0 => read(bench, near),
        1 => bench.store(near, &[value]),
        2 => copy(bench, near, depths),
        3 => draw_texture(bench, near),
        4 => draw_with(bench, &[]),
        _ => draw_with(
            bench,
            &[
                COLORS | near & 0xFF_FFFF,
                COLOR_STRIDE | strides[0],
                DEPTH_BUFFER | depths & 0xFF_FFFF,
                DEPTH_STRIDE | 0x4_0000 | strides[1],
                format,
                end,
            ],
        ),
    }
}

#[test]
fn random_buffers_and_accesses_give_the_same_bytes() {
    software_gpu::run(
        "kept_targets::random_buffers_and_accesses_give_the_same_bytes",
        |device| {
            for seed in 1..=25 {
                let mut random = Random(seed);
                let mut benches = benches(device, seed);
                for _ in 0..12 {
                    let step = random_step(&mut random);
                    benches.iter_mut().for_each(&step);
                }
                assert_same_state(&format!("seed {seed}"), benches);
            }
        },
    );
}
