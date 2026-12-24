//! Draws the graphics of the PSP with the GPU of the host. See docs/design.md#renderer.

mod error;
pub mod target;

pub use error::Error;

use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer},
        state::State,
    },
    memory::Memory,
};
use sdl3::gpu::Device;

pub struct GpuRenderer {
    _device: Device,
}

impl GpuRenderer {
    pub fn new(device: Device) -> Result<Self, Error> {
        Ok(Self { _device: device })
    }
}

impl Renderer for GpuRenderer {
    fn draw(&mut self, _: &Draw<'_>, _: &State, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn write_back(&mut self, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }
}
