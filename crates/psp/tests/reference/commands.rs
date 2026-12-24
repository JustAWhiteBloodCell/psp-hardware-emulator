//! Makes the state of the graphics engine from commands.

use psp_core::{
    address::PhysAddr, device::Device as _, graphics_engine::GraphicsEngine, memory::Memory,
};

const LIST: u32 = 0x0800_1000;
const LIST_REGISTER: u32 = 0x108;
const RUN_REGISTER: u32 = 0x100;
const END: u32 = 0x0C00_0000;

pub const WORLD: u32 = 0x3A;
pub const VIEW: u32 = 0x3C;
pub const PROJECTION: u32 = 0x3E;
pub const VIEWPORT_SCALE: u32 = 0x42;
pub const VIEWPORT_CENTER: u32 = 0x45;

/// A row for each column of the matrix.
pub const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];

/// A list of commands with their arguments.
#[derive(Clone)]
pub struct Commands(Vec<u32>);

impl Commands {
    /// The matrices change nothing, but W is 1. The viewport changes nothing.
    pub fn new() -> Self {
        let mut projection = [0.0; 16];
        for index in [0, 5, 10, 15] {
            projection[index] = 1.0;
        }
        Self(Vec::new())
            .matrix(WORLD, &IDENTITY)
            .matrix(VIEW, &IDENTITY)
            .matrix(PROJECTION, &projection)
            .floats(VIEWPORT_SCALE, &[1.0, 1.0, 1.0])
    }

    pub fn number(mut self, command: u32, argument: u32) -> Self {
        self.0.push(command << 24 | argument);
        self
    }

    /// A command has only the highest 24 bits, so the test must use a number without low bits.
    pub fn float(self, command: u32, value: f32) -> Self {
        assert_eq!(value.to_bits() & 0xFF, 0, "{value} does not fit");
        self.number(command, value.to_bits() >> 8)
    }

    /// Subsequent commands.
    pub fn floats(self, first: u32, values: &[f32]) -> Self {
        (first..)
            .zip(values)
            .fold(self, |commands, (command, &value)| {
                commands.float(command, value)
            })
    }

    pub fn matrix(self, select: u32, values: &[f32]) -> Self {
        values
            .iter()
            .fold(self.number(select, 0), |commands, &value| {
                commands.float(select + 1, value)
            })
    }

    /// The engine has the state after the commands.
    pub fn run(&self) -> GraphicsEngine {
        let mut memory = Memory::new([0; 0x1000]);
        for (at, word) in (LIST..).step_by(4).zip(self.0.iter().chain([&END])) {
            memory.write(PhysAddr(at), word.to_le_bytes()).unwrap();
        }
        let mut engine = GraphicsEngine::default();
        engine.write(LIST_REGISTER, LIST, &mut memory).unwrap();
        engine.write(RUN_REGISTER, 1, &mut memory).unwrap();
        engine
    }
}
