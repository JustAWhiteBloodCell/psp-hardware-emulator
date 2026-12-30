//! Gives the machine the GPU of the host. See docs/design.md#renderer.

use crate::{
    draw_watch::{DrawWatch, WatchingRenderer},
    renderer::{GpuRenderer, screen_image::ScreenImage},
    service::Link,
};
use psp_core::graphics_engine::{GraphicsEngine, Stalls, renderer::Renderer};
use sdl3::gpu::{Device, ShaderFormat};
use std::{
    cell::{Cell, OnceCell},
    error::Error,
    rc::Rc,
};

/// The options of the user for the draws.
#[derive(Default)]
pub struct Options {
    pub stalls: Stalls,
    pub watches: Vec<Rc<dyn DrawWatch>>,
    pub gpu: Gpu,
    /// The GPU is in the main thread, and this run is not. Then `gpu` has no use.
    pub link: Option<Rc<Link>>,
}

/// All machines of one run use the same device, because a window can have only one. They share
/// no buffer, and only the image of the screen. After an error, the next call tries again.
#[derive(Default)]
pub struct Gpu {
    device: OnceCell<Device>,
    made: Cell<u64>,
    /// The last picture that a renderer of the run showed without the memory.
    pub screen: Rc<ScreenImage>,
}

impl Gpu {
    /// All devices that the program made.
    pub fn made(&self) -> u64 {
        self.made.get()
    }

    pub fn device(&self) -> Result<Device, Box<dyn Error>> {
        if let Some(device) = self.device.get() {
            return Ok(device.clone());
        }
        let video = sdl3::init()?.video()?;
        let device = Device::new(&video, ShaderFormat::SPIRV, false)?;
        self.made.set(self.made.get() + 1);
        Ok(self.device.get_or_init(|| device).clone())
    }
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
    let mut renderer =
        renderer(options).map_err(|error| format!("there is no renderer: {error}"))?;
    for watch in &options.watches {
        renderer = Box::new(WatchingRenderer::new(renderer, watch.clone()));
    }
    Ok(GraphicsEngine::with_renderer(renderer).with_stalls(options.stalls))
}

fn renderer(Options { gpu, link, .. }: &Options) -> Result<Box<dyn Renderer>, Box<dyn Error>> {
    Ok(match link {
        Some(link) => Box::new(link.renderer()?),
        None => Box::new(GpuRenderer::new(gpu.device()?)?.with_screen(gpu.screen.clone())),
    })
}
