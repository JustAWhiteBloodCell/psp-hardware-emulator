//! Draws in one pass share the pipeline and the images. See docs/design.md#repeated-settings

use crate::{
    bench::{Bench, RECTANGLES, SIDE, TARGET},
    software_gpu,
};
use psp_core::address::PhysAddr;
use sdl3::gpu::Device;

const FIRST_TEXTURE: u32 = 0xA001_0000;
const SECOND_TEXTURE: u32 = 0xA001_1000;
const NO_TEXTURE: u32 = 0x1E00_0000;
const TEXTURE_ON: u32 = 0x1E00_0001;
/// The mask has complete bytes, so it is a part of the pipeline.
const ONLY_RED: u32 = 0xE8FF_FF00;
const ALL_COLORS: u32 = 0xE800_0000;
const BLENDING: [u32; 2] = [0x2100_0001, 0xDF00_0032];

/// The commands before each draw, and the number of its place.
type Draws<'a> = &'a [(&'a [u32], u32)];

/// A pass starts with one pipeline and one pair of images.
const CASES: [(&str, Draws<'_>, u64); 7] = [
    ("same state", &[(&[], 0), (&[], 1), (&[], 2)], 2),
    (
        "a different texture, and the first one again",
        &[(&[], 0), (&[SECOND_TEXTURE], 1), (&[FIRST_TEXTURE], 2)],
        4,
    ),
    (
        "no texture",
        &[(&[], 0), (&[NO_TEXTURE], 1), (&[TEXTURE_ON], 2)],
        4,
    ),
    (
        "a different pipeline, and the first one again",
        &[(&[], 0), (&[ONLY_RED], 1), (&[ALL_COLORS], 2)],
        4,
    ),
    (
        "both are different",
        &[(&[], 0), (&[ONLY_RED, SECOND_TEXTURE], 1)],
        4,
    ),
    (
        "old colors in one pass",
        &[(&BLENDING, 0), (&[], 1), (&[], 2)],
        2,
    ),
    (
        "the same place needs a new pass",
        &[(&BLENDING, 0), (&[], 0)],
        4,
    ),
];

/// Returns the pixels and the number of the settings.
fn draw_all(device: &Device, draws: Draws<'_>, is_one_list: bool) -> (Vec<u32>, u64) {
    let mut bench = Bench::new(device);
    let texels: Vec<u32> = (1..=0x800)
        .map(|at: u32| at.wrapping_mul(0x9E37_79B1))
        .collect();
    bench.store(0x0801_0000, &texels);
    let corners = draws.iter().flat_map(|&(_, place)| {
        let start = place * 4;
        [[0, start], [4, start + 4]]
            .map(|[side, at]| [side | side << 16, 0x80FF_FFFF, at | at << 16, 0])
    });
    bench.store(0x0800_2000, corners.collect::<Vec<_>>().as_flattened());
    let start = [
        0x1280_011E,
        TEXTURE_ON,
        FIRST_TEXTURE,
        0xA808_0000 | SIDE,
        0xB800_0404,
        0xC300_0003,
        0xC900_0003,
        0x0100_2000,
    ];
    bench.run(&start).unwrap();
    let draws = draws
        .iter()
        .map(|(commands, _)| [commands, &[RECTANGLES | 2][..]].concat());
    let lists: Vec<_> = if is_one_list {
        vec![draws.collect::<Vec<_>>().concat()]
    } else {
        draws.collect()
    };
    for list in lists {
        bench.run(&list).unwrap();
    }
    let pixel = |at| u32::from_le_bytes(bench.memory.read(PhysAddr(at)).unwrap());
    let pixels = (TARGET..TARGET + SIDE * SIDE * 4).step_by(4).map(pixel);
    let settings = bench.renderer.borrow().pass_settings();
    (pixels.collect(), settings)
}

#[test]
fn a_pass_gets_each_setting_one_time() {
    software_gpu::run(
        "pass_settings::a_pass_gets_each_setting_one_time",
        |device| {
            for (name, draws, settings) in CASES {
                let (one, count) = draw_all(device, draws, true);
                let (many, _) = draw_all(device, draws, false);
                assert_eq!(count, settings, "{name}");
                assert_eq!(one, many, "{name}");
            }
        },
    );
}
