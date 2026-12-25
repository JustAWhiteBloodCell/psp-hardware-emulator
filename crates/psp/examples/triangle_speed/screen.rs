//! A graphics engine that draws one list again and again. The numbers of the commands are in
//! docs/hardware/graphics-engine.md#commands

use crate::scenes::{HEIGHT, Random, Scene, WIDTH};
use psp::renderer::{Error, GpuRenderer};
use psp_core::{
    address::PhysAddr, device::Device as _, fault::Fault, graphics_engine::GraphicsEngine,
    memory::Memory,
};
use sdl3::gpu::Device;

const LIST_REGISTER: u32 = 0x108;
const RUN_REGISTER: u32 = 0x100;
const LIST: u32 = 0x0810_0000;
const VERTICES: u32 = 0x0820_0000;
const COLORS: u32 = 0x0400_0000;
const STRIDE: u32 = 512;

const TRIANGLES: u32 = 0x0403_0000;
const END: u32 = 0x0C00_0000;

/// A color of 32 bits and a position of three floating-point numbers.
const VERTEX_TYPE: u32 = 0x1200_019C;
const SETTINGS: [u32; 11] = [
    0x1008_0000, // the high bits of the addresses
    VERTEX_TYPE,
    0x9C00_0000,                                                  // the color buffer
    0x9D04_0000 | STRIDE,                                         // its stride
    0xD200_0003,                                                  // RGBA8888
    0x1600_0000 | 1023 << 10 | 1023,                              // the end of the region
    0xD500_0000 | (HEIGHT as u32 - 1) << 10 | (WIDTH as u32 - 1), // the scissor area
    0x5000_0001,                                                  // smooth shading
    0x2100_0001,                                                  // alpha blending
    0xDF00_0032,
    0xD700_FFFF, // the last depth
];

pub struct Screen {
    engine: GraphicsEngine,
    memory: Memory,
    pub triangles: usize,
}

impl Screen {
    /// The renderer reads the positions if this number of triangles or more needs copies.
    pub fn new(
        device: &Device,
        scene: Scene,
        count: u16,
        fewest_to_read: usize,
    ) -> Result<Self, Error> {
        let mut renderer = GpuRenderer::new(device.clone())?;
        renderer.set_fewest_to_read(fewest_to_read);
        let corners = scene.corners(count);
        let mut random = Random(9);
        let vertices = corners.iter().flat_map(|&[x, y]| {
            let position = [part(x, WIDTH), part(y, HEIGHT), 0.0].map(f32::to_bits);
            [random.next()].into_iter().chain(position)
        });
        let vertices: Vec<u32> = vertices.collect();
        let draw = [
            VERTICES & 0xFF_FFFF | 0x0100_0000,
            TRIANGLES | corners.len() as u32,
            END,
        ];
        let list = [&SETTINGS[..], &view(), &[0x1008_0000], &draw].concat();
        let mut screen = Self {
            engine: GraphicsEngine::with_renderer(Box::new(renderer)),
            memory: Memory::new([0; 0x1000]),
            triangles: corners.len() / 3,
        };
        screen.store(VERTICES, &vertices);
        screen.store(LIST, &list);
        Ok(screen)
    }

    /// The result is in the memory at the end.
    pub fn draw(&mut self) -> Result<(), Fault> {
        self.engine.write(LIST_REGISTER, LIST, &mut self.memory)?;
        self.engine.write(RUN_REGISTER, 1, &mut self.memory)
    }

    pub fn pixels(&self) -> Vec<[u8; 4]> {
        let addresses = (COLORS..)
            .step_by(4)
            .take((STRIDE * u32::from(HEIGHT)) as usize);
        addresses
            .map(|at| {
                self.memory
                    .read(PhysAddr(at))
                    .expect("the color buffer is in the memory")
            })
            .collect()
    }

    fn store(&mut self, start: u32, words: &[u32]) {
        for (at, word) in (start..).step_by(4).zip(words) {
            let result = self.memory.write(PhysAddr(at), word.to_le_bytes());
            result.expect("the list and the vertices are in the memory");
        }
    }
}

/// -1 is the left or the top side of the screen, and 1 is the opposite side.
fn part(at: u16, size: u16) -> f32 {
    f32::from(at) / f32::from(size) * 2.0 - 1.0
}

/// Matrices that change nothing, and a viewport with the size of the screen.
fn view() -> Vec<u32> {
    let float = |command: u32, value: f32| command << 24 | value.to_bits() >> 8;
    let matrix = |select: u32, rows: usize| {
        let number = move |at: usize| f32::from(u8::from(at / rows == at % rows));
        let numbers = (0..rows * 4).map(move |at| float(select + 1, number(at)));
        [select << 24].into_iter().chain(numbers)
    };
    let [x, y] = [WIDTH, HEIGHT].map(|size| f32::from(size) / 2.0);
    let viewport = [x, y, 32767.0, 2048.0 + x, 2048.0 + y, 32767.0];
    let viewport = (0x42..)
        .zip(viewport)
        .map(|(command, value)| float(command, value));
    // The world, the view and the projection.
    let matrices = matrix(0x3A, 3)
        .chain(matrix(0x3C, 3))
        .chain(matrix(0x3E, 4));
    let offset = [0x4C00_8000, 0x4D00_8000];
    matrices.chain(viewport).chain(offset).collect()
}
