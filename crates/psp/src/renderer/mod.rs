//! Draws the graphics of the PSP with the GPU of the host. See docs/design.md#renderer.

pub mod back;
mod bands;
pub mod decoded_textures;
pub mod depth_target;
mod error;
mod front;
mod geometry;
mod groups;
mod kept_targets;
mod lines;
mod opaque;
mod order;
mod pass_settings;
mod passes;
mod pieces;
mod pipeline;
mod read_back;
mod reciprocals;
pub mod remote;
mod rules;
mod sampling;
pub mod screen_image;
mod shapes;
mod sharing;
mod steps;
mod switches;
pub mod target;
pub mod target_list;
mod targets;
pub mod texture;
mod tiles;
mod waiting;

pub use error::Error;
pub use geometry::Geometry;
pub use pipeline::Pipelines;

use back::Back;
use error::report;
use front::Front;
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer},
        state::State,
    },
    memory::Memory,
    scanout::Framebuffer,
};
use screen_image::ScreenImage;
use sdl3::gpu::Device;
use std::{ops::Range, rc::Rc};

/// The two parts of the renderer in one thread.
pub struct GpuRenderer {
    front: Front,
    back: Back,
}

impl GpuRenderer {
    pub fn new(device: Device) -> Result<Self, Error> {
        let geometry = Geometry::new(&device)?;
        let pipelines = Pipelines::new(&device)?;
        Self::with_programs(device, geometry, pipelines)
    }

    /// The GPU driver needs a long time to make the programs, so renderers of the same device can
    /// share them.
    pub fn with_programs(
        device: Device,
        geometry: Geometry,
        pipelines: Pipelines,
    ) -> Result<Self, Error> {
        Ok(Self {
            front: Front::new(),
            back: Back::new(device, geometry, pipelines)?,
        })
    }

    /// The renderer shows its pictures in this image.
    #[must_use]
    pub fn with_screen(mut self, screen: Rc<ScreenImage>) -> Self {
        self.back.screen = screen;
        self
    }

    /// All pixels that the renderer copied for draws that need the present pixels.
    pub fn copied_pixels(&self) -> u64 {
        self.back.targets.copied_pixels()
    }

    /// How many color and depth buffers went from the memory to the GPU.
    pub fn target_uploads(&self) -> u64 {
        self.back.targets.kept.uploads()
    }

    /// How many color and depth buffers went from the GPU to the memory. Each one is a wait.
    pub fn target_write_backs(&self) -> u64 {
        self.back.targets.kept.write_backs()
    }

    /// All render passes on the GPU. Each one has a cost, so a test can find too many of them.
    pub fn render_passes(&self) -> u64 {
        self.back.passes.count()
    }

    /// All textures that the renderer decoded. A draw with the same texture must not add one.
    pub fn decoded_textures(&self) -> u64 {
        self.front.decoded_textures()
    }

    /// How many times the CPU waited for the positions of triangles.
    pub fn waits(&self) -> u64 {
        self.back.passes.waits()
    }

    /// The copy commands for these positions. Each one has a cost, also for few triangles.
    pub fn position_copies(&self) -> u64 {
        self.back.passes.position_copies()
    }

    /// The bytes that these copies have.
    pub fn position_bytes(&self) -> u64 {
        self.back.passes.position_bytes()
    }

    /// The pipelines and pairs of images that the passes got. Each one has a cost.
    pub fn pass_settings(&self) -> u64 {
        self.back.passes.settings()
    }

    /// All buffers that the renderer made. After the first frames, similar frames must not add one.
    pub fn new_buffers(&self) -> u64 {
        self.back.passes.new_buffers()
            + self.back.targets.kept.new_buffers()
            + self.back.texture_upload.made()
    }

    /// The CPU waits for the positions if this number of shapes needs copies of the old colors. The
    /// number has no effect on the pixels.
    pub fn set_fewest_to_read(&mut self, shapes: usize) {
        self.back.passes.fewest_to_read = shapes;
    }

    /// All calls of the compute shaders. Each one has a cost, also for few vertices.
    pub fn compute_calls(&self) -> u64 {
        self.back.passes.compute_calls()
    }

    /// The bytes of the largest buffer on the GPU. The number has no effect on the pixels.
    pub fn set_largest_buffer(&mut self, bytes: usize) {
        self.front.largest_buffer = bytes;
        self.back.waiting.largest_buffer = bytes;
    }

    /// The largest number of waiting draws. The number has no effect on the pixels.
    pub fn set_most_draws(&mut self, draws: usize) {
        self.back.waiting.most_draws = draws;
    }

    /// The bytes of all images that waiting draws can keep. The number has no effect on the pixels.
    pub fn set_most_image_bytes(&mut self, bytes: usize) {
        self.back.waiting.most_image_bytes = bytes;
    }
}

impl Renderer for GpuRenderer {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        self.front
            .draw(draw, state, memory, &mut self.back)
            .map_err(|error| report(&error))
    }

    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.front
            .write_back(area, memory, &mut self.back)
            .map_err(|error| report(&error))
    }

    fn show(&mut self, picture: &Framebuffer) -> Result<bool, Fault> {
        self.front
            .show(picture, &mut self.back)
            .map_err(|error| report(&error))
    }
}
