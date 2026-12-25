//! Draws the graphics of the PSP with the GPU of the host. See docs/design.md#renderer.

mod bands;
pub mod decoded_textures;
mod depth_target;
mod error;
mod geometry;
mod groups;
mod lines;
mod passes;
mod pieces;
mod pipeline;
mod read_back;
mod reciprocals;
mod rules;
mod sampling;
mod shapes;
mod sharing;
mod steps;
mod switches;
pub mod target;
mod targets;
pub mod texture;
mod tiles;

pub use error::Error;
pub use geometry::Geometry;

use decoded_textures::DecodedTextures;
use error::report;
use geometry::Model;
use passes::{Job, Passes, Shapes};
use pipeline::Pipelines;
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer, Shape},
        state::{Area, State},
    },
    memory::Memory,
};
use rules::Rules;
use sampling::Sampling;
use sdl3::gpu::{Device, GraphicsPipeline};
use std::mem;
use steps::Step;
use target::Part;
use targets::Targets;

/// Each waiting draw can keep a texture on the GPU, so a long list must not collect all its draws.
const MOST_WAITING: usize = 256;

/// In bytes. See docs/design.md#decoded-textures.
const MOST_DECODED: usize = 64 << 20;

pub struct GpuRenderer {
    device: Device,
    pipelines: Pipelines,
    passes: Passes,
    targets: Targets,
    textures: DecodedTextures<sampling::Decoded>,
    /// The GPU does not have these draws. All of them use the present targets.
    waiting: Vec<Job>,
}

impl GpuRenderer {
    pub fn new(device: Device) -> Result<Self, Error> {
        let geometry = Geometry::new(&device)?;
        Self::with_geometry(device, geometry)
    }

    /// The GPU driver needs a long time to compile the geometry programs, so renderers can share
    /// them.
    pub fn with_geometry(device: Device, geometry: Geometry) -> Result<Self, Error> {
        Ok(Self {
            pipelines: Pipelines::new(&device)?,
            passes: Passes::new(&device, geometry)?,
            targets: Targets::default(),
            textures: DecodedTextures::new(MOST_DECODED),
            waiting: Vec::new(),
            device,
        })
    }

    /// All pixels that the renderer copied for draws that need the present pixels.
    pub fn copied_pixels(&self) -> u64 {
        self.targets.copied_pixels()
    }

    /// All render passes on the GPU. Each one has a cost, so a test can find too many of them.
    pub fn render_passes(&self) -> u64 {
        self.passes.count()
    }

    /// All textures that the renderer decoded. A draw with the same texture must not add one.
    pub fn decoded_textures(&self) -> u64 {
        self.textures.count()
    }

    /// How many times the CPU waited for the positions of triangles.
    pub fn waits(&self) -> u64 {
        self.passes.waits()
    }

    /// The CPU waits for the positions if this number of shapes needs copies of the old colors. The
    /// number has no effect on the pixels.
    pub fn set_fewest_to_read(&mut self, shapes: usize) {
        self.passes.fewest_to_read = shapes;
    }

    /// All calls of the compute shaders. Each one has a cost, also for few vertices.
    pub fn compute_calls(&self) -> u64 {
        self.passes.compute_calls()
    }

    fn draw_shapes(
        &mut self,
        draw: &Draw<'_>,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        switches::examine(draw, state)?;
        switches::examine_surface(draw, state)?;
        let is_through = state.vertex_type().is_through;
        let is_flat = is_through || matches!(draw.shape, Shape::Screen(_));
        let (shapes, shape_size) = match draw.shape {
            Shape::Primitive(primitive) | Shape::Screen(primitive) if is_flat => {
                let is_smooth = state.has_smooth_shading();
                let triangles = shapes::triangles(primitive, draw.vertices, is_smooth);
                (Shapes::Flat(triangles), shapes::size(primitive))
            }
            Shape::Primitive(_) | Shape::Screen(_) | Shape::Surface(_) => {
                let model = Model::new(draw, state)?;
                let size = model.shape_size();
                (Shapes::Model(Box::new(model)), size)
            }
        };
        // An incomplete shape does not need its texture.
        if shapes.is_empty() {
            return Ok(());
        }
        let sampling = Sampling::read(&self.device, state, memory, &mut self.textures)?;
        let steps = self.steps(steps::steps(switches::primitive(draw, state), state))?;
        let Some(area) = switches::drawing_area(state)? else {
            return Ok(());
        };
        if steps.is_empty() {
            return Ok(());
        }
        self.read_targets(state, area, memory)?;
        self.waiting.push(Job {
            shape_size,
            shapes,
            steps,
            sampling,
            area,
            stride: state.color_buffer().stride,
            reads_old_colors: switches::reads_old_colors(state),
            has_depth: switches::depth(state).is_some(),
        });
        if self.waiting.len() == MOST_WAITING {
            self.draw_waiting()?;
        }
        Ok(())
    }

    fn steps(&mut self, steps: Vec<Step>) -> Result<Vec<(GraphicsPipeline, Rules)>, Error> {
        let steps = steps.into_iter();
        steps
            .map(|step| Ok((self.pipelines.get(&self.device, step.key)?, step.rules)))
            .collect()
    }

    fn read_targets(
        &mut self,
        state: &State,
        area: Area,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        let color = state.color_buffer();
        let lines_after = area.end.0 / color.stride;
        let part = Part {
            lines: area.end.1 + 1 + lines_after,
            last_line: if lines_after == 0 {
                area.end.0 + 1
            } else {
                color.stride
            },
        };
        let depth = switches::depth(state).map(|_| state.depth_buffer());
        if self.targets.contain(color, depth, part) {
            return Ok(());
        }
        self.draw_waiting()?;
        self.targets.read(&self.device, color, depth, part, memory)
    }

    fn draw_waiting(&mut self) -> Result<(), Error> {
        let jobs = mem::take(&mut self.waiting);
        self.passes.draw(&self.device, &jobs, &mut self.targets)
    }

    fn write_targets(&mut self, memory: &mut Memory) -> Result<(), Error> {
        self.draw_waiting()?;
        self.targets.write(memory)
    }
}

impl Renderer for GpuRenderer {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        self.draw_shapes(draw, state, memory).map_err(report)
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.write_targets(memory).map_err(report)
    }
}
