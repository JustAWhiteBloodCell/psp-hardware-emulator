//! Draws with the transformation, and compares the pixels with the reference in `geometry`.
//!
//! The reference makes triangles in screen coordinates. The renderer draws them in through mode,
//! which has its own tests. See docs/testing.md#calculations-on-the-gpu

use crate::{
    bench::{Bench, SIDE, SMOOTH, TARGET, TRIANGLES, scissor_end},
    geometry::{ClipVertex, Flat, Vertex, add_fog, add_second_color, divide_by_q, triangle},
};
use psp_core::{
    address::PhysAddr,
    graphics_engine::{renderer::Renderer, state::State},
};
use sdl3::gpu::Device;

pub const WORLD: u32 = 0x3A;
pub const VIEW: u32 = 0x3C;
pub const PROJECTION: u32 = 0x3E;
pub const VIEWPORT: u32 = 0x42;
pub const DEPTH_CLAMP: u32 = 0x1C00_0001;
pub const VERTICES: u32 = 0x0820_0000;
/// Texture coordinates, a color of 32 bits and a position. All numbers are in floating point.
pub const VERTEX_TYPE: u32 = 0x1200_019F;
/// The same with a normal in floating point.
pub const TYPE_WITH_NORMAL: u32 = VERTEX_TYPE | 3 << 5;
const NO_TEXTURE: [u32; 1] = [0x1E00_0000];
pub const THROUGH_TYPE: u32 = 0x1280_019F;
const GRADIENT: u32 = 0x0830_0000;
const GRADIENT_SIDE: u8 = 128;
/// The texture of `gradient`.
pub const GRADIENT_TEXTURE: [u32; 6] = [
    0x1E00_0001,
    0xA000_0000 | GRADIENT & 0xFF_FFFF,
    0xA808_0000 | GRADIENT_SIDE as u32,
    0xB800_0707,
    0xC300_0003,
    0xC900_0003,
];
pub const DEPTHS: u32 = TARGET + 0x1000;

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

/// Each vertex has the first `weights` weights.
pub fn words(vertices: &[Vertex], weights: usize, has_normal: bool) -> Vec<u32> {
    let vertices = vertices.iter();
    vertices
        .flat_map(|vertex| {
            let color = u32::from_le_bytes(vertex.color);
            let normal = vertex.normal.into_iter().filter(move |_| has_normal);
            let floats = normal.chain(vertex.position).map(f32::to_bits);
            let texture = vertex.texture.map(f32::to_bits);
            let weights = vertex.weights.into_iter().take(weights).map(f32::to_bits);
            weights.chain(texture).chain([color]).chain(floats)
        })
        .collect()
}

/// A bench with a depth buffer. A nearer pixel has a larger depth.
pub fn deep_bench(device: &Device) -> Bench {
    with_depths(Bench::new(device))
}

pub fn with_depths<R: Renderer + 'static>(mut bench: Bench<R>) -> Bench<R> {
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

/// The red of each texel is its column, and its green is the line. Thus a color shows the texture
/// coordinates of its pixel.
pub fn gradient(bench: &mut Bench) -> [u32; 6] {
    let lines = (0..GRADIENT_SIDE).flat_map(|line| (0..GRADIENT_SIDE).map(move |at| (at, line)));
    let texels = lines.map(|(column, line)| u32::from_le_bytes([column, line, 0, 0xFF]));
    bench.store(GRADIENT, &texels.collect::<Vec<u32>>());
    GRADIENT_TEXTURE
}

/// The draw command must have the vertex address `VERTICES`.
pub fn draw(bench: &mut Bench, commands: &[u32], vertices: &[Vertex], command: u32) {
    bench.run(commands).unwrap();
    let kind = bench.state().vertex_type();
    let weights = if kind.weight == 0 {
        0
    } else {
        kind.weight_count
    };
    let words = words(vertices, weights as usize, kind.normal != 0);
    bench.store(VERTICES, &words);
    let draw = [0x1008_0000, 0x0120_0000, command];
    bench.run(&draw).unwrap();
}

/// The position that the GE uses in through mode. It keeps 1/16 pixel, and it goes toward 0.
pub fn on_a_step(vertex: &Vertex) -> Vertex {
    let [x, y, depth] = vertex.position;
    let step = |value: f32| (value * 16.0).trunc() / 16.0;
    Vertex {
        position: [step(x), step(y), depth.floor()],
        ..*vertex
    }
}

/// Draws the triangles of the reference with the same state.
pub fn draw_reference(
    device: &Device,
    commands: &[u32],
    triangles: impl Fn(&State) -> Vec<[ClipVertex; 3]>,
) -> Bench {
    draw_flat(device, commands, TRIANGLES, |state| {
        let triangles = triangles(state);
        let corners = triangles.iter();
        corners
            .flat_map(|corners| triangle(corners, state))
            .collect()
    })
}

/// Draws the shapes of the reference in through mode. Through mode has no second color and no fog, so
/// the CPU adds them to each pixel.
pub fn draw_flat(
    device: &Device,
    commands: &[u32],
    primitive: u32,
    vertices: impl Fn(&State) -> Vec<Flat>,
) -> Bench {
    let layer = |changes: &[u32], color: &dyn Fn(&Flat) -> [f32; 4]| {
        let commands = [commands, changes].concat();
        draw_layer(device, &commands, primitive, &vertices, color)
    };
    let mut bench = layer(&[], &|vertex| vertex.color);
    if !bench.state().has_separate_specular() && bench.state().fog().is_none() {
        return bench;
    }
    let second = layer(&NO_TEXTURE, &|vertex| {
        let [red, green, blue] = vertex.second_color;
        [red, green, blue, 0.0]
    });
    // Green and blue show that the pixel is in a shape.
    let fog = layer(&[NO_TEXTURE[0], SMOOTH], &|vertex| {
        [vertex.fog, 255.0, 255.0, 0.0]
    });
    for at in 0..SIDE * SIDE {
        let layers = [&bench, &second, &fog].map(|layer| layer.pixel(at % SIDE, at / SIDE));
        let [color, second, [level, 255, 255, _]] = layers.map(u32::to_le_bytes) else {
            continue;
        };
        let ([color @ .., alpha], [second @ .., _]) = (color, second);
        let color = add_second_color(color, second, bench.state());
        let [red, green, blue] = add_fog(color, level, bench.state());
        let color = u32::from_le_bytes([red, green, blue, alpha]);
        bench.store(TARGET + at * 4, &[color]);
    }
    bench
}

/// Draws one value of the vertices as the color.
fn draw_layer(
    device: &Device,
    commands: &[u32],
    primitive: u32,
    vertices: impl Fn(&State) -> Vec<Flat>,
    color: impl Fn(&Flat) -> [f32; 4],
) -> Bench {
    let mut bench = deep_bench(device);
    gradient(&mut bench);
    bench.run(commands).unwrap();
    let vertices = vertices(bench.state()).into_iter();
    let vertices = vertices.map(|vertex| Vertex {
        position: vertex.position,
        color: color(&vertex).map(|value| value as u8),
        texture: divide_by_q(vertex.texture, GRADIENT_SIDE.into())
            .map(|at| at * f32::from(GRADIENT_SIDE)),
        ..Vertex::default()
    });
    let vertices: Vec<Vertex> = vertices.collect();
    let command = primitive | vertices.len() as u32;
    draw(&mut bench, &[THROUGH_TYPE], &vertices, command);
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

/// An environment texture with random lights and a world matrix that turns the normals.
pub fn environment(bench: &mut Bench, random: &mut Random) -> Vec<u32> {
    let lights = [random.below(4), random.below(4)];
    let mut commands = gradient(bench).to_vec();
    commands.extend([
        0xC000_0002,
        0xC100_0000 | lights[1] << 8 | lights[0],
        // The scale and the offset have no effect.
        float(0x48, 0.25),
        float(0x4A, 0.5),
        0x5100_0000 | random.below(2),
        // The coordinate 1 is the last texel.
        0xC700_0101,
    ]);
    // Each light has a type and components.
    commands.extend((0x5F..0x63).map(|at| at << 24 | random.below(3) << 8 | random.below(3)));
    // One light has the position (0, 0, 0).
    commands.extend((0x63..0x6C).map(|at| float(at, random.float(2.0))));
    let world: Vec<f32> = (0..12)
        .map(|at| if at < 9 { random.float(1.0) } else { 0.0 })
        .collect();
    commands.extend(matrix(WORLD, &world));
    // The third row is the direction to the viewer.
    let (x, y) = (random.float(0.5), random.float(0.5));
    let view = [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
    commands.extend(matrix(VIEW, &view));
    commands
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
