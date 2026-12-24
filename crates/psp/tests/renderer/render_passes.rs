//! The renderer collects the draws of a list. See docs/design.md#waiting-draws

use super::{
    bench::{
        Bench, LINE_STRIP, POINTS, RECTANGLES, SIDE, TARGET, TRIANGLE_FAN, TRIANGLES, scissor_end,
    },
    software_gpu,
};
use psp_core::address::PhysAddr;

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
            // The image of the old colors changes between two passes only.
            ("blending", [&blend[..], &DRAW].concat(), 2),
            (
                "a draw after blending",
                [&blend[..], &[0x2100_0000], &DRAW].concat(),
                1,
            ),
            ("depth", [&DRAW[..], &depth, &DRAW, &no_depth].concat(), 3),
            ("two buffers", [&DRAW[..], &DRAW, &second].concat(), 2),
            // Without a limit, the textures of a long list can fill the memory of the GPU.
            ("a long list", DRAW.repeat(600), 3),
        ];
        for (name, commands, passes) in cases {
            let mut bench = Bench::new(device);
            bench
                .draw(&[], RECTANGLES, &[(1, 1, 7), (5, 5, 7)])
                .unwrap();
            let before = bench.renderer.borrow().render_passes();
            bench.run(&[&DEPTH_BUFFER[..], &commands].concat()).unwrap();
            let after = bench.renderer.borrow().render_passes();
            assert_eq!(after - before, passes, "{name}");
        }
    });
}

#[test]
fn one_list_gives_the_same_pixels_as_many_lists() {
    software_gpu::run(
        "render_passes::one_list_gives_the_same_pixels_as_many_lists",
        |device| {
            for seed in 1..=4 {
                let mut random = Random(seed);
                let draws: Vec<Vec<u32>> = (0..700).map(|_| random.draw()).collect();
                let vertices: Vec<u32> = (0..700 * 6).flat_map(|_| random.vertex()).collect();
                let texels: Vec<u32> = (0..256).map(|_| random.next()).collect();
                let bench = || {
                    let mut bench = Bench::new(device);
                    bench.store(0x0805_0000, &vertices);
                    bench.store(TEXTURE, &texels);
                    // The first vertex address. Each draw starts after the last one.
                    bench.run(&[0x0105_0000]).unwrap();
                    bench
                };
                let (mut one, mut many) = (bench(), bench());
                one.run(&draws.concat()).unwrap();
                for draw in &draws {
                    many.run(draw).unwrap();
                }
                let (one, many) = (pixels(&one), pixels(&many));
                assert_eq!(one, many, "seed {seed}");
            }
        },
    );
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

    /// All state that changes, and one draw.
    fn draw(&mut self) -> Vec<u32> {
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
            0xDE00_0000 | self.below(8),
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
