//! Draws the graphics of the PSP with the GPU of the host. See docs/design.md#renderer.

mod depth_target;
mod error;
mod groups;
mod lines;
mod pipeline;
mod rules;
mod sampling;
mod shapes;
mod steps;
mod switches;
pub mod target;
mod targets;
pub mod texture;

pub use error::Error;

use error::report;
use gpu::{Image, Kind};
use pipeline::Pipelines;
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer},
        state::{Area, State},
    },
    memory::Memory,
};
use sampling::Sampling;
use sdl3::{
    gpu::{
        Buffer, BufferBinding, CommandBuffer, Device, GraphicsPipeline, Sampler, SamplerCreateInfo,
        TextureSamplerBinding, Viewport,
    },
    rect::Rect,
};
use shapes::Triangle;
use std::{iter, ops::Range};
use steps::Step;
use target::Part;
use targets::Targets;

/// The range of the screen coordinates. The vertex shader has the same number.
const VIEWPORT: f32 = 1024.0;

pub struct GpuRenderer {
    device: Device,
    /// The shader reads single texels, so the settings of the sampler have no effect.
    sampler: Sampler,
    /// The shader always needs its images. This one is for a draw that does not use them.
    blank: Image,
    pipelines: Pipelines,
    targets: Targets,
    render_passes: u64,
}

/// One draw after all calculations of the CPU.
struct Job {
    triangles: Vec<Triangle>,
    /// The shader reads the colors from before each group.
    groups: Vec<Range<usize>>,
    steps: Vec<Step>,
    sampling: Sampling,
    area: Area,
    reads_old_colors: bool,
    has_depth: bool,
}

impl GpuRenderer {
    pub fn new(device: Device) -> Result<Self, Error> {
        let blank = Image::new(&device, Kind::Color, 1, 1)?;
        blank.upload(&[0; 4])?;
        Ok(Self {
            sampler: device.create_sampler(SamplerCreateInfo::new())?,
            blank,
            pipelines: Pipelines::new(&device)?,
            targets: Targets::default(),
            render_passes: 0,
            device,
        })
    }

    /// All pixels that the renderer copied for draws that need the present pixels.
    pub fn copied_pixels(&self) -> u64 {
        self.targets.copied_pixels()
    }

    /// All render passes on the GPU. Each one has a cost, so a test can find too many of them.
    pub fn render_passes(&self) -> u64 {
        self.render_passes
    }

    fn draw_shapes(
        &mut self,
        draw: &Draw<'_>,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        switches::examine(state)?;
        let primitive = switches::primitive(draw, state)?;
        let triangles = shapes::triangles(primitive, draw.vertices, state.has_smooth_shading());
        let sampling = Sampling::read(&self.device, state, memory)?;
        let steps = steps::steps(primitive, state);
        let Some(area) = switches::drawing_area(state)? else {
            return Ok(());
        };
        if triangles.is_empty() || steps.is_empty() {
            return Ok(());
        }
        let has_depth = switches::depth(state).is_some();
        self.read_targets(state, area, has_depth, memory)?;
        let reads_old_colors = switches::reads_old_colors(state);
        let groups = if reads_old_colors {
            groups::groups(&triangles)
        } else {
            iter::once(0..triangles.len()).collect()
        };
        self.run(&Job {
            triangles,
            groups,
            steps,
            sampling,
            area,
            reads_old_colors,
            has_depth,
        })
    }

    fn read_targets(
        &mut self,
        state: &State,
        area: Area,
        has_depth: bool,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        let part = Part {
            lines: area.end.1 + 1,
            last_line: area.end.0 + 1,
        };
        self.targets
            .read(&self.device, state.color_buffer(), part, memory)?;
        if has_depth {
            self.targets
                .read_depth(&self.device, state.depth_buffer(), part, memory)?;
        }
        Ok(())
    }

    fn run(&mut self, job: &Job) -> Result<(), Error> {
        let vertices = gpu::vertex_buffer(&self.device, &shapes::bytes(&job.triangles))?;
        let pipelines = job.steps.iter().map(|step| step.key);
        let pipelines: Vec<GraphicsPipeline> = pipelines
            .map(|key| self.pipelines.get(&self.device, key))
            .collect::<Result<_, _>>()?;
        let command = self.device.acquire_command_buffer()?;
        for group in &job.groups {
            let result = self.record(&command, job, group, &vertices, &pipelines);
            if let Err(error) = result {
                command.cancel();
                return Err(error);
            }
        }
        Ok(command.submit()?)
    }

    fn record(
        &mut self,
        command: &CommandBuffer,
        job: &Job,
        group: &Range<usize>,
        vertices: &Buffer,
        pipelines: &[GraphicsPipeline],
    ) -> Result<(), Error> {
        if job.reads_old_colors {
            let triangles = &job.triangles[group.clone()];
            let Some(area) = groups::covered_area(triangles, job.area) else {
                return Ok(());
            };
            self.targets.copy_colors(&self.device, command, area)?;
        }
        let old_colors = self.targets.old_colors().filter(|_| job.reads_old_colors);
        let images = [job.sampling.image.as_ref(), old_colors].map(|image| {
            TextureSamplerBinding::new()
                .with_texture(image.unwrap_or(&self.blank).texture())
                .with_sampler(&self.sampler)
        });
        self.render_passes += 1;
        // The copy uses the same place for its settings, so this must be after it.
        command.push_fragment_uniform_data(0, &job.sampling.settings);
        self.targets
            .render(&self.device, command, job.has_depth, |pass| {
                self.device
                    .set_viewport(pass, Viewport::new(0.0, 0.0, VIEWPORT, VIEWPORT, 0.0, 1.0));
                pass.set_scissor(scissor(job.area));
                for (step, pipeline) in job.steps.iter().zip(pipelines) {
                    pass.bind_graphics_pipeline(pipeline);
                    pass.bind_vertex_buffers(0, &[BufferBinding::new().with_buffer(vertices)]);
                    pass.bind_fragment_samplers(0, &images);
                    command.push_fragment_uniform_data(1, &step.rules);
                    pass.draw_primitives(group.len() * 3, 1, group.start * 3, 0);
                }
            })
    }
}

fn scissor(area: Area) -> Rect {
    let (width, height) = (area.end.0 - area.start.0, area.end.1 - area.start.1);
    Rect::new(
        area.start.0 as i32,
        area.start.1 as i32,
        width + 1,
        height + 1,
    )
}

impl Renderer for GpuRenderer {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        self.draw_shapes(draw, state, memory).map_err(report)
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.targets.write(memory).map_err(report)
    }
}
