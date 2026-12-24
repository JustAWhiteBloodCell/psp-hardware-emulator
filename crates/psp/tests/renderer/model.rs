//! Draws with the transformation, and compares the pixels with the reference in `geometry`.
//!
//! The reference makes triangles in screen coordinates. The renderer draws them in through mode,
//! which has its own tests. See docs/testing.md#calculations-on-the-gpu

use crate::{
    bench::{Bench, SIDE, TARGET, TRIANGLES, scissor_end},
    geometry::{ClipVertex, Vertex, clip, to_screen},
};
use psp_core::{address::PhysAddr, graphics_engine::state::State};
use sdl3::gpu::Device;

pub const WORLD: u32 = 0x3A;
pub const VIEW: u32 = 0x3C;
pub const PROJECTION: u32 = 0x3E;
pub const VIEWPORT: u32 = 0x42;
pub const DEPTH_CLAMP: u32 = 0x1C00_0001;
pub const VERTICES: u32 = 0x0820_0000;
/// Texture coordinates, a color of 32 bits and a position. All numbers are in floating point.
pub const VERTEX_TYPE: u32 = 0x1200_019F;
const THROUGH_TYPE: u32 = 0x1280_019F;
const DEPTHS: u32 = TARGET + 0x1000;

/// The highest 24 bits of the number.
pub fn float(command: u32, value: f32) -> u32 {
    command << 24 | value.to_bits() >> 8
}

/// A command has only 24 bits, so the tests use numbers that fit.
pub fn fit(value: f32) -> f32 {
    f32::from_bits(value.to_bits() & !0xFF)
}

pub fn matrix(select: u32, values: &[f32]) -> Vec<u32> {
    let values = values.iter().map(|&value| float(select + 1, value));
    [select << 24].into_iter().chain(values).collect()
}

/// The matrices change nothing, and W is 1. The point (-1, -1) is the first corner of the buffer,
/// and (1, 1) is its end.
pub fn identity() -> Vec<u32> {
    let columns = |rows: usize| {
        let number = move |at: usize| f32::from(u8::from(at / rows == at % rows));
        (0..rows * 4).map(number).collect::<Vec<f32>>()
    };
    let half = f32::from(SIDE as u16) / 2.0;
    let viewport = [half, half, 32767.0, 2048.0 + half, 2048.0 + half, 32767.0];
    let mut commands = [
        matrix(WORLD, &columns(3)),
        matrix(VIEW, &columns(3)),
        matrix(PROJECTION, &columns(4)),
    ]
    .concat();
    commands.extend(
        (VIEWPORT..)
            .zip(viewport)
            .map(|(at, value)| float(at, value)),
    );
    commands.extend([
        0x4C00_0000 | (2048 * 16), // the screen offset
        0x4D00_0000 | (2048 * 16),
        0xD600_0000, // the depth range
        0xD700_FFFF,
        float(0x48, 1.0), // the scale of the texture
        float(0x49, 1.0),
        VERTEX_TYPE,
        0x1008_0000,
    ]);
    commands
}

pub fn words(vertices: &[Vertex]) -> Vec<u32> {
    let vertices = vertices.iter();
    vertices
        .flat_map(|vertex| {
            let [u, v] = vertex.texture.map(f32::to_bits);
            let [x, y, z] = vertex.position.map(f32::to_bits);
            [u, v, u32::from_le_bytes(vertex.color), x, y, z]
        })
        .collect()
}

/// A bench with a depth buffer. A nearer pixel has a larger depth.
pub fn deep_bench(device: &Device) -> Bench {
    let mut bench = Bench::new(device);
    let commands = [
        0x9E00_0000 | DEPTHS & 0xFF_FFFF,
        0x9F04_0000 | SIDE,
        0x2300_0001,
        0xDE00_0007,
        scissor_end(SIDE - 1, SIDE - 1),
    ];
    bench.run(&commands).unwrap();
    bench
}

/// The draw command must have the vertex address `VERTICES`.
pub fn draw(bench: &mut Bench, commands: &[u32], vertices: &[Vertex], command: u32) {
    bench.store(VERTICES, &words(vertices));
    let draw = [0x1008_0000, 0x0120_0000, command];
    bench.run(&[commands, &draw].concat()).unwrap();
}

/// Draws the triangles of the reference with the same state.
pub fn draw_reference(
    device: &Device,
    commands: &[u32],
    triangles: impl Fn(&State) -> Vec<[ClipVertex; 3]>,
) -> Bench {
    let mut bench = deep_bench(device);
    bench.run(commands).unwrap();
    let state = bench.state();
    let screen = |vertex: &ClipVertex| {
        let screen = to_screen(vertex, state).unwrap();
        Vertex {
            position: [screen.position[0], screen.position[1], screen.depth],
            color: vertex.color.map(|value| value.round() as u8),
            ..Vertex::default()
        }
    };
    let triangles = triangles(state);
    let clipped = triangles.iter().flat_map(|corners| clip(corners, state));
    let vertices: Vec<Vertex> = clipped.flatten().map(|vertex| screen(&vertex)).collect();
    let count = vertices.len() as u32;
    draw(&mut bench, &[THROUGH_TYPE], &vertices, TRIANGLES | count);
    bench
}

fn read(bench: &Bench, start: u32, bytes: u32) -> Vec<u8> {
    let addresses = start..start + bytes;
    let bytes = addresses.map(|at| bench.memory.read::<1>(PhysAddr(at)).unwrap()[0]);
    bytes.collect()
}

/// The colors can be different by the tolerance. The depths must be equal.
pub fn assert_same(name: &str, drawn: &Bench, expected: &Bench, tolerance: u8) {
    let size = SIDE * SIDE;
    let [colors, expected_colors] = [drawn, expected].map(|bench| read(bench, TARGET, size * 4));
    for (at, (color, expected)) in colors.iter().zip(expected_colors).enumerate() {
        let (x, y) = (at / 4 % SIDE as usize, at / 4 / SIDE as usize);
        assert!(
            color.abs_diff(expected) <= tolerance,
            "{name}: part {} of ({x}, {y}) is {color}, not {expected}",
            at % 4
        );
    }
    let [depths, expected] = [drawn, expected].map(|bench| read(bench, DEPTHS, size * 2));
    assert_eq!(depths, expected, "{name}: the depths");
}

/// Numbers that are the same in each run.
pub struct Random(pub u32);

impl Random {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    pub fn below(&mut self, end: u32) -> u32 {
        (self.next() >> 8) % end
    }

    /// From -limit to limit.
    pub fn float(&mut self, limit: f32) -> f32 {
        let part = f32::from((self.next() >> 8) as u16) / 32768.0 - 1.0;
        fit(part * limit)
    }

    pub fn vertex(&mut self, limit: f32) -> Vertex {
        Vertex {
            position: std::array::from_fn(|_| self.float(limit)),
            color: self.next().to_le_bytes(),
            ..Vertex::default()
        }
    }
}
