//! The renderer collects the draws of a list. See docs/design.md#waiting-draws

use super::{
    bench::{
        Bench, LINE_STRIP, POINTS, RECTANGLES, SIDE, TARGET, TRIANGLE_FAN, TRIANGLES, scissor_end,
    },
    software_gpu,
};
use psp_core::address::PhysAddr;
use sdl3::gpu::Device;

const FIRST_TARGET: u32 = 0x9C00_1000;
const SECOND_TARGET: u32 = 0x9C00_2000;
const DEPTH_BUFFER: [u32; 2] = [0x9E00_3000, 0x9F00_0000 | SIDE];
const DEPTH_ON: [u32; 2] = [0x2300_0001, 0xDE00_0007];
const DEPTH_OFF: u32 = 0x2300_0000;
const BLEND_ON: u32 = 0x2100_0001;
const TEXTURE: u32 = 0x0803_0000;

/// Draws the same rectangle again.
const DRAW: [u32; 2] = [0x0100_2000, RECTANGLES | 2];

#[test]
fn draws_share_a_render_pass() {
    software_gpu::run("render_passes::draws_share_a_render_pass", |device| {
        let blend = [&[BLEND_ON, 0xDF00_0032][..], &DRAW].concat();
        let depth = [&DEPTH_ON[..], &DRAW].concat();
        let no_depth = [&[DEPTH_OFF][..], &DRAW].concat();
        let second = [&[SECOND_TARGET][..], &DRAW].concat();
        let cases = [
            ("same state", DRAW.repeat(100), 1),
            // The second draw has the same place, so it needs a new copy.
            ("blending", [&blend[..], &DRAW].concat(), 2),
            (
                "a draw after blending",
                [&blend[..], &[0x2100_0000], &DRAW].concat(),
                1,
            ),
            ("depth", [&DRAW[..], &depth, &DRAW, &no_depth].concat(), 3),
            ("two buffers", [&DRAW[..], &DRAW, &second].concat(), 2),
            ("a long list", DRAW.repeat(600), 1),
        ];
        for (name, commands, passes) in cases {
            let mut bench = Bench::new(device);
            bench
                .draw(&[], RECTANGLES, &[(1, 1, 7), (5, 5, 7)])
                .unwrap();
            let before = bench.renderer.borrow().render_passes();
            let commands = [&DEPTH_BUFFER[..], &commands].concat();
            bench.run_without_a_reader(&commands).unwrap();
            bench.write_all();
            let after = bench.renderer.borrow().render_passes();
            assert_eq!(after - before, passes, "{name}");
        }
    });
}

/// A call of a compute shader has a limit, so a list must not collect all its draws.
#[test]
fn the_waiting_draws_have_a_limit() {
    software_gpu::run("render_passes::the_waiting_draws_have_a_limit", |device| {
        // The limit, the draws of the list and the groups of draws.
        for (limit, draws, groups) in [(3, 3, 1), (3, 4, 2), (3, 7, 3), (1, 3, 3)] {
            let mut bench = Bench::new(device);
            bench
                .draw(&[], RECTANGLES, &[(1, 1, 7), (5, 5, 7)])
                .unwrap();
            bench.renderer.borrow_mut().set_most_draws(limit);
            let before = bench.renderer.borrow().render_passes();
            bench.run(&DRAW.repeat(draws)).unwrap();
            let passes = bench.renderer.borrow().render_passes() - before;
            assert_eq!(passes, groups, "{draws} draws, limit {limit}");
        }
    });
}

#[test]
fn one_list_gives_the_same_pixels_as_many_lists() {
    software_gpu::run(
        "render_passes::one_list_gives_the_same_pixels_as_many_lists",
        |device| {
            for seed in 1..=8 {
                let mut random = Random(seed);
                let draws: Vec<Vec<u32>> = (0..350)
                    .map(|number| random.draw((seed + number % 2) % 8))
                    .collect();
                let vertices: Vec<u32> = (0..350 * 6).flat_map(|_| random.vertex()).collect();
                let texels: Vec<u32> = (0..256).map(|_| random.next()).collect();
                let (one, _) = run_lists(device, &vertices, &texels, &[draws.concat()]);
                let (many, _) = run_lists(device, &vertices, &texels, &draws);
                assert_eq!(one, many, "seed {seed}");
            }
        },
    );
}

/// A rectangle from its first corner to the pixel before its second corner.
type Square = [(i16, i16); 2];

/// Commands before each draw, and its rectangle.
type Draws<'a> = &'a [(&'a [u32], Square)];

const BLENDING: [u32; 2] = [BLEND_ON, 0xDF00_0032];
/// XOR with the old color.
const XOR: [u32; 2] = [0x2800_0001, 0xE600_0006];
const STENCIL: [u32; 3] = [0x2400_0001, 0xDCFF_0001, 0xDD04_0404];
const BIT_MASK: u32 = 0xE80F_3355;

/// All draws are in one list. Returns the pixels and the number of the render passes.
fn squares(device: &Device, draws: Draws<'_>, is_one_list: bool) -> (Vec<u32>, u64) {
    let mut bench = Bench::new(device);
    let corners = draws.iter().flat_map(|(_, square)| square);
    let words = (0x8010_2030..).step_by(0x0705_0301).zip(corners);
    let words = words.flat_map(|(color, &(x, y))| [color, x as u32 | (y as u32) << 16, 0x100]);
    bench.store(0x0800_2000, &words.collect::<Vec<u32>>());
    bench.run(&DEPTH_BUFFER).unwrap();
    bench.run(&[0x0100_2000]).unwrap();
    let before = bench.renderer.borrow().render_passes();
    let lists = draws
        .iter()
        .map(|(commands, _)| [commands, &[RECTANGLES | 2][..]].concat());
    if is_one_list {
        bench.run(&lists.collect::<Vec<_>>().concat()).unwrap();
    } else {
        for list in lists {
            bench.run(&list).unwrap();
        }
    }
    let passes = bench.renderer.borrow().render_passes() - before;
    (pixels(&bench), passes)
}

#[test]
fn draws_without_a_common_pixel_share_a_render_pass() {
    software_gpu::run(
        "render_passes::draws_without_a_common_pixel_share_a_render_pass",
        |device| {
            let first = [(0, 0), (4, 4)];
            let beside = [(4, 0), (8, 4)];
            let at_a_pixel = [(3, 3), (7, 7)];
            let apart = [(8, 8), (12, 12)];
            let opaque: &[u32] = &[0x2100_0000];
            let depth: &[u32] = &[BLEND_ON, 0xDF00_0032, 0x2300_0001, 0xDE00_0007];
            // The first area is the largest one, because a larger area needs a new image.
            let right: &[u32] = &[BLEND_ON, 0xDF00_0032, 0xD400_0004, scissor_end(15, 15)];
            let left: &[u32] = &[0xD400_0000, scissor_end(3, 15)];
            let left_with_one_column: &[u32] = &[0xD400_0000, scissor_end(4, 15)];
            let wide = [(0, 0), (16, 4)];
            let cases: [(&str, Draws<'_>, u64); 16] = [
                ("apart", &[(&BLENDING, first), (&[], apart)], 1),
                ("one side", &[(&BLENDING, first), (&[], beside)], 1),
                ("one pixel", &[(&BLENDING, first), (&[], at_a_pixel)], 2),
                ("same place", &[(&BLENDING, first), (&[], first)], 2),
                (
                    "the third covers the first",
                    &[(&BLENDING, first), (&[], beside), (&[], first)],
                    2,
                ),
                (
                    "the third covers the second",
                    &[(&BLENDING, first), (&[], beside), (&[], beside)],
                    2,
                ),
                (
                    "a new pass forgets the draws before it",
                    &[
                        (&BLENDING, first),
                        (&[], beside),
                        (&[], first),
                        (&[], beside),
                    ],
                    2,
                ),
                (
                    "reads an opaque draw",
                    &[(opaque, first), (&BLENDING, at_a_pixel)],
                    2,
                ),
                (
                    "beside an opaque draw",
                    &[(opaque, first), (&BLENDING, beside)],
                    1,
                ),
                (
                    "an opaque draw on a different one",
                    &[(&BLENDING, first), (opaque, at_a_pixel)],
                    1,
                ),
                (
                    "reads an opaque draw in a pass that has a copy",
                    &[(&BLENDING, first), (opaque, beside), (&BLENDING, beside)],
                    2,
                ),
                ("two areas", &[(right, wide), (left, wide)], 1),
                (
                    "two areas with a common column",
                    &[(right, wide), (left_with_one_column, wide)],
                    2,
                ),
                (
                    "different reasons for a copy",
                    &[
                        (&BLENDING, first),
                        (&XOR, beside),
                        (&STENCIL, apart),
                        (&[BIT_MASK], [(0, 8), (4, 12)]),
                    ],
                    1,
                ),
                ("depth", &[(depth, first), (&[], beside)], 1),
                (
                    "depth for one draw only",
                    &[(depth, first), (&[DEPTH_OFF], beside)],
                    2,
                ),
            ];
            for (name, draws, passes) in cases {
                let (one, count) = squares(device, draws, true);
                let (many, _) = squares(device, draws, false);
                assert_eq!(count, passes, "{name}");
                assert_eq!(one, many, "{name}");
            }
        },
    );
}

/// Small shapes have few common pixels, so many of them share a pass.
#[test]
fn small_draws_have_the_same_pixels_in_a_shared_pass() {
    software_gpu::run(
        "render_passes::small_draws_have_the_same_pixels_in_a_shared_pass",
        |device| {
            for seed in 1..=8 {
                let mut random = Random(seed);
                let texels: Vec<u32> = (0..256).map(|_| random.next()).collect();
                let (mut vertices, mut draws) = (Vec::new(), Vec::new());
                for number in 0..100 {
                    let mut draw = random.draw(seed - 1);
                    let end = draw.pop().unwrap();
                    draw.extend(random.masks());
                    // A different buffer, a larger area or a change of the depth test starts a pass.
                    draw.extend([FIRST_TARGET, scissor_end(15, 15)]);
                    let [left, top] = [4; 2].map(|end| random.below(end));
                    draw.push(0xD400_0000 | top << 10 | left);
                    draw.push(0x2300_0000 | ((number / 25) % 2));
                    draw.push(end);
                    let place = [random.below(14), random.below(14)];
                    vertices.extend((0..end & 0xFFFF).flat_map(|_| random.near(place)));
                    draws.push(draw);
                }
                let (one, few) = run_lists(device, &vertices, &texels, &[draws.concat()]);
                let (many, all) = run_lists(device, &vertices, &texels, &draws);
                assert_eq!(one, many, "seed {seed}");
                assert!(few * 3 < all * 2, "seed {seed}: {few} of {all} passes");
            }
        },
    );
}

/// Returns the pixels and the number of the render passes. The renderer ends with the function,
/// because the software driver needs many megabytes for its pipelines.
fn run_lists(
    device: &Device,
    vertices: &[u32],
    texels: &[u32],
    lists: &[Vec<u32>],
) -> (Vec<u32>, u64) {
    let mut bench = Bench::new(device);
    bench.store(0x0805_0000, vertices);
    bench.store(TEXTURE, texels);
    // The first vertex address. Each draw starts after the last one.
    bench.run(&[0x0105_0000]).unwrap();
    for list in lists {
        bench.run(list).unwrap();
    }
    let passes = bench.renderer.borrow().render_passes();
    (pixels(&bench), passes)
}

/// The two color buffers and the depth buffer.
fn pixels(bench: &Bench) -> Vec<u32> {
    let word = |at| u32::from_le_bytes(bench.memory.read(PhysAddr(at)).unwrap());
    (TARGET..TARGET + 0x3000).step_by(4).map(word).collect()
}

struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn below(&mut self, end: u32) -> u32 {
        (self.next() >> 8) % end
    }

    /// Texture coordinates, a color, and a position that can be out of the area.
    fn vertex(&mut self) -> [u32; 4] {
        let [u, v, x, y] = [16; 4].map(|end| self.below(end));
        let depth = self.below(0x1_0000);
        [u | v << 16, self.next(), (x + 2) | (y + 2) << 16, depth]
    }

    /// A vertex that is less than 4 pixels from the place.
    fn near(&mut self, place: [u32; 2]) -> [u32; 4] {
        let [u, v, x, y] = [16, 16, 4, 4].map(|end| self.below(end));
        let depth = self.below(0x1_0000);
        let position = (place[0] + x + 1) | (place[1] + y + 1) << 16;
        [u | v << 16, self.next(), position, depth]
    }

    /// The write masks and a logic operation.
    fn masks(&mut self) -> [u32; 4] {
        [
            0xE800_0000 | [0, 0xFF, 0x0F_3355][self.below(3) as usize],
            0xE900_0000 | [0, 0x3C][self.below(2) as usize],
            0x2800_0000 | u32::from(self.below(4) == 0),
            0xE600_0000 | self.below(16),
        ]
    }

    /// All state that changes, and one draw. The caller selects the comparison of the depths. Each
    /// one has its own pipelines, and all of them together need much memory.
    fn draw(&mut self, comparison: u32) -> Vec<u32> {
        let target = [FIRST_TARGET, SECOND_TARGET][usize::from(self.below(8) == 0)];
        // The second texture is the color buffer.
        let texture = [TEXTURE, TARGET][usize::from(self.below(8) == 0)];
        let (primitive, count) = [
            (POINTS, 6),
            (LINE_STRIP, 3),
            (TRIANGLES, 6),
            (TRIANGLE_FAN, 4),
            (RECTANGLES, 4),
        ][self.below(5) as usize];
        let mut commands = vec![
            0x1280_011E,
            target,
            0xA000_0000 | texture & 0xFF_FFFF,
            0xA800_0000 | (texture >> 24) << 16 | SIDE,
            0xB800_0404,
            0xC300_0003,
            0xC900_0000 | self.below(5),
            0x1E00_0000 | self.below(2),
            0x2100_0000 | u32::from(self.below(4) == 0),
            0xDF00_0032,
            0x2300_0000 | self.below(2),
            0xDE00_0000 | comparison,
            0xE700_0000 | self.below(2),
            0x2400_0000 | u32::from(self.below(4) == 0),
            0xDCFF_0001,
            0xDD04_0500,
            0x5000_0000 | self.below(2),
            scissor_end(8 + self.below(8), 8 + self.below(8)),
        ];
        commands.extend(DEPTH_BUFFER);
        commands.push(primitive | count);
        commands
    }
}
