//! Gives the machine the GPU of the host. See docs/design.md#renderer.

use crate::{
    pixel_watch::{PixelWatch, WatchingRenderer},
    renderer::GpuRenderer,
};
use psp_core::graphics_engine::{GraphicsEngine, Stalls, renderer::Renderer};
use sdl3::gpu::{Device, ShaderFormat};
use std::{error::Error, rc::Rc};

/// The options of the user for the draws.
#[derive(Default)]
pub struct Options {
    pub stalls: Stalls,
    pub watch: Option<Rc<PixelWatch>>,
}

/// A program with no draw commands does not need a GPU, so an error is only a message here.
/// The first draw command then stops the machine.
pub fn engine(options: &Options) -> GraphicsEngine {
    engine_with_renderer(options).unwrap_or_else(|error| {
        eprintln!("warning: there is no renderer, so a draw stops the machine: {error}");
        GraphicsEngine::default()
    })
}

pub fn engine_with_renderer(options: &Options) -> Result<GraphicsEngine, Box<dyn Error>> {
    let renderer = renderer().map_err(|error| format!("there is no renderer: {error}"))?;
    let renderer: Box<dyn Renderer> = match &options.watch {
        Some(watch) => Box::new(WatchingRenderer::new(renderer, watch.clone())),
        None => Box::new(renderer),
    };
    Ok(GraphicsEngine::with_renderer(renderer).with_stalls(options.stalls))
}

fn renderer() -> Result<GpuRenderer, Box<dyn Error>> {
    let video = sdl3::init()?.video()?;
    let device = Device::new(&video, ShaderFormat::SPIRV, false)?;
    Ok(GpuRenderer::new(device)?)
}
