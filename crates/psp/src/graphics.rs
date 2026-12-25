//! Gives the machine the GPU of the host. See docs/design.md#renderer.

use crate::renderer::GpuRenderer;
use psp_core::graphics_engine::{GraphicsEngine, Stalls};
use sdl3::gpu::{Device, ShaderFormat};
use std::error::Error;

/// A program with no draw commands does not need a GPU, so an error is only a message here.
/// The first draw command then stops the machine.
pub fn engine(stalls: Stalls) -> GraphicsEngine {
    engine_with_renderer(stalls).unwrap_or_else(|error| {
        eprintln!("warning: there is no renderer, so a draw stops the machine: {error}");
        GraphicsEngine::default()
    })
}

pub fn engine_with_renderer(stalls: Stalls) -> Result<GraphicsEngine, Box<dyn Error>> {
    let renderer = renderer().map_err(|error| format!("there is no renderer: {error}"))?;
    Ok(GraphicsEngine::with_renderer(Box::new(renderer)).with_stalls(stalls))
}

fn renderer() -> Result<GpuRenderer, Box<dyn Error>> {
    let video = sdl3::init()?.video()?;
    let device = Device::new(&video, ShaderFormat::SPIRV, false)?;
    Ok(GpuRenderer::new(device)?)
}
