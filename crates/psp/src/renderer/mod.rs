//! Draws the graphics of the PSP with the GPU of the host. See docs/design.md#renderer.

mod depth_target;
mod error;
mod pipeline;
mod sampling;
mod shapes;
mod switches;
pub mod target;
mod targets;
pub mod texture;

pub use error::Error;

use error::report;
use pipeline::{Key, Pipelines};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer},
        state::State,
    },
    memory::Memory,
};
use sampling::Sampling;
use sdl3::{
    gpu::{BufferBinding, Device, Sampler, SamplerCreateInfo, Viewport},
    rect::Rect,
};
use target::Part;
use targets::Targets;

/// The range of the screen coordinates. The vertex shader has the same number.
const VIEWPORT: f32 = 1024.0;

pub struct GpuRenderer {
    device: Device,
    sampler: Sampler,
    pipelines: Pipelines,
    targets: Targets,
}

impl GpuRenderer {
    pub fn new(device: Device) -> Result<Self, Error> {
        Ok(Self {
            sampler: device.create_sampler(SamplerCreateInfo::new())?,
            pipelines: Pipelines::new(&device)?,
            targets: Targets::default(),
            device,
        })
    }

    fn draw_shapes(
        &mut self,
        draw: &Draw<'_>,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        switches::examine(state)?;
        let shapes = shapes::triangles(draw, state.has_smooth_shading())?;
        let sampling = Sampling::read(&self.device, state, memory)?;
        let key = Key {
            writes: switches::writes(state)?,
            culling: switches::culling(draw.primitive, state),
            is_textured: sampling.is_some(),
            depth: switches::depth(state),
        };
        let Some(area) = switches::drawing_area(state)? else {
            return Ok(());
        };
        let has_effect = key.writes != [false; 4] || key.depth.is_some_and(|rule| rule.is_written);
        if shapes.is_empty() || !has_effect {
            return Ok(());
        }
        let part = Part {
            lines: area.end.1 + 1,
            last_line: area.end.0 + 1,
        };
        self.targets
            .read(&self.device, state.color_buffer(), part, memory)?;
        if key.depth.is_some() {
            self.targets
                .read_depth(&self.device, state.depth_buffer(), part, memory)?;
        }
        let (width, height) = (area.end.0 - area.start.0, area.end.1 - area.start.1);
        let scissor = Rect::new(
            area.start.0 as i32,
            area.start.1 as i32,
            width + 1,
            height + 1,
        );
        let vertices = gpu::vertex_buffer(&self.device, &shapes::bytes(&shapes))?;
        let pipeline = self.pipelines.get(&self.device, key)?;
        self.targets
            .render(&self.device, key.depth.is_some(), |command, pass| {
                pass.bind_graphics_pipeline(&pipeline);
                if let Some(sampling) = &sampling {
                    sampling.bind(&self.sampler, command, pass);
                }
                self.device
                    .set_viewport(pass, Viewport::new(0.0, 0.0, VIEWPORT, VIEWPORT, 0.0, 1.0));
                pass.set_scissor(scissor);
                pass.bind_vertex_buffers(0, &[BufferBinding::new().with_buffer(&vertices)]);
                pass.draw_primitives(shapes.len() * 3, 1, 0, 0);
            })
    }
}

impl Renderer for GpuRenderer {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        self.draw_shapes(draw, state, memory).map_err(report)
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.targets.write(memory).map_err(report)
    }
}
