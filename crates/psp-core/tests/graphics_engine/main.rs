//! All lists in these tests are invented.

mod closed_memory;
mod copy;
mod drawing;
mod feedback;
mod list;
mod model_vertices;
mod open_shape;
mod palette;
mod ranges;
mod recorder;
mod registers;
mod single_vertex;
mod state;
mod surfaces;
mod texture_memory;
mod vertices;

use psp_core::{
    address::PhysAddr, device::Device, fault::Fault, graphics_engine::GraphicsEngine,
    memory::Memory,
};

const RUN: u32 = 0x100;
const LIST: u32 = 0x108;
const STALL: u32 = 0x10C;
const CAUSES: u32 = 0x304;
const ENABLE: u32 = 0x308;
const DISABLE: u32 = 0x30C;
const ACKNOWLEDGE: u32 = 0x310;

const FINISH: u32 = 0x0F00_0000;
const END: u32 = 0x0C00_0000;
/// The lists start here. The commands need BASE for the high bits of an address.
const START: u32 = 0x0800_1000;
const BASE: u32 = 0x1008_0000;

struct Bench {
    engine: GraphicsEngine,
    memory: Memory,
}

impl Bench {
    fn new() -> Self {
        Self::with_engine(GraphicsEngine::default())
    }

    fn with_engine(engine: GraphicsEngine) -> Self {
        Self {
            engine,
            memory: Memory::new([0; 0x1000]),
        }
    }

    fn read(&mut self, offset: u32) -> u32 {
        self.engine.read(offset).unwrap()
    }

    fn write(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        self.engine.write(offset, value, &mut self.memory)
    }

    fn store(&mut self, at: u32, commands: &[u32]) {
        for (at, command) in (at..).step_by(4).zip(commands) {
            let bytes = command.to_le_bytes();
            self.memory.write(PhysAddr(at), bytes).unwrap();
        }
    }

    /// Runs a list from `START` without a stall address.
    fn run(&mut self, commands: &[u32]) -> Result<(), Fault> {
        self.store(START, commands);
        self.write(LIST, START)?;
        self.write(STALL, 0)?;
        self.write(RUN, 1)
    }
}
