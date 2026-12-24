//! The graphics engine (GE). See docs/hardware/graphics-engine.md.

pub mod state;

use crate::{device::Device, fault::Fault, memory::Memory};
use state::State;

#[derive(Default)]
pub struct GraphicsEngine {
    state: State,
}

impl GraphicsEngine {
    /// The state for the renderer.
    pub fn state(&self) -> &State {
        &self.state
    }
}

impl Device for GraphicsEngine {
    fn read(&mut self, _: u32) -> Result<u32, Fault> {
        Ok(0)
    }

    fn write(&mut self, _: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
