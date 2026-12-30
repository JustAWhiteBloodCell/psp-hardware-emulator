//! Draws the graphics of the PSP with the GPU of the host. See docs/design.md#renderer.

mod bands;
pub mod decoded_textures;
pub mod depth_target;
mod error;
mod geometry;
mod groups;
mod kept_targets;
mod lines;
mod pass_settings;
mod passes;
mod pieces;
mod pipeline;
mod read_back;
mod reciprocals;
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

use decoded_textures::DecodedTextures;
use error::report;
use geometry::Model;
use gpu::KeptUpload;
use passes::{Job, Passes, Shapes};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer, Shape},
        state::{Area, ColorBuffer, State},
    },
    memory::Memory,
    scanout::Framebuffer,
    screen::{HEIGHT, WIDTH},
};
use rules::Rules;
use sampling::Sampling;
use screen_image::ScreenImage;
use sdl3::gpu::{Device, GraphicsPipeline};
use std::{ops::Range, rc::Rc};
use steps::Step;
use target::{ColorPlace, Part};
use target_list::{Place, Step as TargetStep, TargetList, Wanted};
use targets::Targets;
use waiting::Waiting;

/// In bytes. See docs/design.md#decoded-textures.
const MOST_DECODED: usize = 64 << 20;

pub struct GpuRenderer {
    pipelines: Pipelines,
    passes: Passes,
    target_list: TargetList,
    targets: Targets,
    textures: DecodedTextures<sampling::Decoded>,
    texture_upload: KeptUpload,
    waiting: Waiting,
    screen: Rc<ScreenImage>,
    /// The last field, so the device is still there when the other fields release their parts.
    device: Device,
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
            pipelines,
            passes: Passes::new(&device, geometry)?,
            target_list: TargetList::default(),
            targets: Targets::default(),
            textures: DecodedTextures::new(MOST_DECODED),
            texture_upload: KeptUpload::default(),
            waiting: Waiting::new(),
            screen: Rc::default(),
            device,
        })
    }

    /// The renderer shows its pictures in this image.
    #[must_use]
    pub fn with_screen(self, screen: Rc<ScreenImage>) -> Self {
        Self { screen, ..self }
    }

    /// All pixels that the renderer copied for draws that need the present pixels.
    pub fn copied_pixels(&self) -> u64 {
        self.targets.copied_pixels()
    }

    /// How many color and depth buffers went from the memory to the GPU.
    pub fn target_uploads(&self) -> u64 {
        self.targets.kept.uploads()
    }

    /// How many color and depth buffers went from the GPU to the memory. Each one is a wait.
    pub fn target_write_backs(&self) -> u64 {
        self.targets.kept.write_backs()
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

    /// The copy commands for these positions. Each one has a cost, also for few triangles.
    pub fn position_copies(&self) -> u64 {
        self.passes.position_copies()
    }

    /// The bytes that these copies have.
    pub fn position_bytes(&self) -> u64 {
        self.passes.position_bytes()
    }

    /// The pipelines and pairs of images that the passes got. Each one has a cost.
    pub fn pass_settings(&self) -> u64 {
        self.passes.settings()
    }

    /// All buffers that the renderer made. After the first frames, similar frames must not add one.
    pub fn new_buffers(&self) -> u64 {
        self.passes.new_buffers() + self.targets.kept.new_buffers() + self.texture_upload.made()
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

    /// The bytes of the largest buffer on the GPU. The number has no effect on the pixels.
    pub fn set_largest_buffer(&mut self, bytes: usize) {
        self.waiting.largest_buffer = bytes;
    }

    /// The largest number of waiting draws. The number has no effect on the pixels.
    pub fn set_most_draws(&mut self, draws: usize) {
        self.waiting.most_draws = draws;
    }

    /// The bytes of all images that waiting draws can keep. The number has no effect on the pixels.
    pub fn set_most_image_bytes(&mut self, bytes: usize) {
        self.waiting.most_image_bytes = bytes;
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
        let upload = &mut self.texture_upload;
        let sampling = Sampling::read(&self.device, state, memory, &mut self.textures, upload)?;
        let steps = self.steps(steps::steps(switches::primitive(draw, state), state))?;
        let Some(area) = switches::drawing_area(state)? else {
            return Ok(());
        };
        if steps.is_empty() {
            return Ok(());
        }
        self.read_targets(state, area, memory)?;
        if !self.waiting.has_space(&shapes, &sampling)? {
            self.draw_waiting()?;
        }
        self.waiting.add(Job {
            shape_size,
            shapes,
            steps,
            sampling,
            area,
            stride: state.color_buffer().stride,
            reads_old_colors: switches::reads_old_colors(state),
            has_depth: switches::depth(state).is_some(),
        });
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
        let wanted = Wanted { color, depth, part };
        let steps = self.target_list.select(wanted);
        if steps.is_empty() {
            return Ok(());
        }
        self.draw_waiting()?;
        self.follow(steps, memory)
    }

    fn follow(&mut self, steps: Vec<TargetStep>, memory: &mut Memory) -> Result<(), Error> {
        let kept = &mut self.targets.kept;
        for step in steps {
            match step {
                TargetStep::Write(number, place) => {
                    let bytes = kept.take(number)?;
                    match place {
                        Place::Color(place) => place.write(&bytes, memory)?,
                        Place::Depth(place) => place.write(&bytes, memory)?,
                    }
                }
                TargetStep::Read(number, place) => {
                    let bytes = match place {
                        Place::Color(place) => place.read(memory)?,
                        Place::Depth(place) => place.read(memory)?,
                    };
                    kept.add(&self.device, number, place, &bytes)?;
                }
                TargetStep::Select(color, depth) => kept.select(color, depth),
            }
        }
        Ok(())
    }

    fn draw_waiting(&mut self) -> Result<(), Error> {
        let jobs = self.waiting.take();
        self.passes.draw(&self.device, &jobs, &mut self.targets)
    }

    fn write_targets(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Error> {
        let steps = self.target_list.write(area);
        let is_last = |step: &TargetStep| match step {
            TargetStep::Write(number, _) => self.targets.kept.is_selected(*number),
            TargetStep::Read(..) | TargetStep::Select(..) => false,
        };
        if steps.iter().any(is_last) {
            self.draw_waiting()?;
        }
        self.follow(steps, memory)
    }

    /// Does not wait for the GPU. The window uses the same device, so its commands come later.
    fn show_picture(&mut self, picture: &Framebuffer) -> Result<bool, Error> {
        let buffer = ColorBuffer {
            address: picture.address,
            stride: picture.stride as u32,
            format: picture.format,
        };
        let part = Part {
            lines: HEIGHT as u32,
            last_line: WIDTH as u32,
        };
        let number = self.target_list.displayed(ColorPlace { buffer, part });
        let Some(number) = number.filter(|_| picture.stride >= WIDTH) else {
            return Ok(false);
        };
        // The waiting draws change only the last target.
        if self.targets.kept.is_selected(number) {
            self.draw_waiting()?;
        }
        let image = self.targets.kept.color_with(number);
        passes::submit(&self.device, |command| {
            image.map_or(Ok(()), |image| {
                self.screen.copy(&self.device, command, image)
            })
        })?;
        Ok(true)
    }
}

impl Renderer for GpuRenderer {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        self.draw_shapes(draw, state, memory)
            .map_err(|error| report(&error))
    }

    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.write_targets(area, memory)
            .map_err(|error| report(&error))
    }

    fn show(&mut self, picture: &Framebuffer) -> Result<bool, Fault> {
        self.show_picture(picture).map_err(|error| report(&error))
    }
}
