//! Draws the graphics of the PSP with the GPU of the host. See docs/design.md#renderer.

mod error;
mod pipeline;
mod sampling;
mod shapes;
mod switches;
pub mod target;
pub mod texture;

pub use error::Error;

use pipeline::{Key, Pipelines};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer},
        state::{ColorBuffer, State},
    },
    memory::Memory,
};
use sampling::Sampling;
use sdl3::{
    gpu::{
        BufferBinding, ColorTargetInfo, CommandBuffer, Device, LoadOp, RenderPass, Sampler,
        SamplerCreateInfo, StoreOp, Viewport,
    },
    rect::Rect,
};
use target::{Part, Target};

/// The range of the screen coordinates. The vertex shader has the same number.
const VIEWPORT: f32 = 1024.0;

pub struct GpuRenderer {
    device: Device,
    sampler: Sampler,
    pipelines: Pipelines,
    /// The buffer that the GPU has now. The memory does not have its new pixels.
    target: Option<Target>,
}

impl GpuRenderer {
    pub fn new(device: Device) -> Result<Self, Error> {
        Ok(Self {
            sampler: device.create_sampler(SamplerCreateInfo::new())?,
            pipelines: Pipelines::new(&device)?,
            device,
            target: None,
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
        };
        let Some(area) = switches::drawing_area(state)? else {
            return Ok(());
        };
        if shapes.is_empty() || key.writes == [false; 4] {
            return Ok(());
        }
        let part = Part {
            lines: area.end.1 + 1,
            last_line: area.end.0 + 1,
        };
        self.read_target(state.color_buffer(), part, memory)?;
        let (width, height) = (area.end.0 - area.start.0, area.end.1 - area.start.1);
        let scissor = Rect::new(
            area.start.0 as i32,
            area.start.1 as i32,
            width + 1,
            height + 1,
        );
        let vertices = gpu::vertex_buffer(&self.device, &shapes::bytes(&shapes))?;
        let pipeline = self.pipelines.get(&self.device, key)?;
        self.render(|command, pass| {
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

    /// Keeps the present target if it has the correct pixels.
    fn read_target(
        &mut self,
        buffer: ColorBuffer,
        part: Part,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        let is_correct = |target: &Target| target.contains(buffer, part);
        if !self.target.as_ref().is_some_and(is_correct) {
            self.write_target(memory)?;
            self.target = Some(Target::read(&self.device, buffer, part, memory)?);
        }
        Ok(())
    }

    fn write_target(&mut self, memory: &mut Memory) -> Result<(), Error> {
        match self.target.take() {
            Some(target) => target.write(memory),
            None => Ok(()),
        }
    }

    /// Runs `record` in a render pass that keeps the present pixels.
    fn render(&self, record: impl FnOnce(&CommandBuffer, &RenderPass)) -> Result<(), Error> {
        let Some(target) = &self.target else {
            return Ok(());
        };
        let color = ColorTargetInfo::default()
            .with_texture(target.image().texture())
            .with_load_op(LoadOp::LOAD)
            .with_store_op(StoreOp::STORE);
        let command = self.device.acquire_command_buffer()?;
        match self.device.begin_render_pass(&command, &[color], None) {
            Ok(pass) => {
                record(&command, &pass);
                self.device.end_render_pass(pass);
                Ok(command.submit()?)
            }
            Err(error) => {
                command.cancel();
                Err(error.into())
            }
        }
    }
}

impl Renderer for GpuRenderer {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        Ok(self.draw_shapes(draw, state, memory)?)
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        Ok(self.write_target(memory)?)
    }
}
