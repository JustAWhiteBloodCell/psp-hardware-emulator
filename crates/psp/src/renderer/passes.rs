//! Draws many jobs with one command buffer and few render passes.
//! See docs/design.md#waiting-draws

use super::{
    Error,
    geometry::{Buffers, Geometry, Model, RESULTS},
    pass_settings::PassSettings,
    pieces::{Piece, flat_corners, pieces},
    read_back::{self, FEWEST_TO_READ},
    reciprocals::{self, Table},
    rules::Rules,
    sampling::Sampling,
    shapes::{self, POSITION_SIZE, Triangle, VERTEX_SIZE},
    sharing::{Share, shares},
    targets::Targets,
};
use gpu::{Image, KeptBuffer, KeptDownload, Kind};
use psp_core::graphics_engine::state::Area;
use sdl3::{
    gpu::{
        Buffer, BufferUsageFlags, CommandBuffer, Device, GraphicsPipeline, RenderPass, Sampler,
        SamplerCreateInfo, TextureSamplerBinding, Viewport,
    },
    rect::Rect,
};
use std::ops::Range;

/// The range of the screen coordinates. The vertex shader has the same number.
const VIEWPORT: f32 = 1024.0;

/// One draw of the PSP after all calculations of the CPU.
pub struct Job {
    pub shapes: Shapes,
    /// The GPU does these steps for each group of triangles.
    pub steps: Vec<(GraphicsPipeline, Rules)>,
    pub sampling: Sampling,
    pub area: Area,
    /// The stride of the color buffer.
    pub stride: u32,
    /// The number of triangles in each shape.
    pub shape_size: usize,
    pub reads_old_colors: bool,
    pub has_depth: bool,
}

pub enum Shapes {
    /// Triangles in screen coordinates.
    Flat(Vec<Triangle>),
    Model(Box<Model>),
}

pub struct Passes {
    geometry: Geometry,
    buffers: Buffers,
    /// The vertices of all triangles.
    vertices: KeptBuffer,
    positions: KeptDownload,
    /// The shader reads single texels, so the settings of the sampler have no effect.
    sampler: Sampler,
    /// The shader always needs its images. This one is for a draw that does not use them.
    blank: Image,
    reciprocals: Table,
    count: u64,
    /// See `read_back::FEWEST_TO_READ`.
    pub fewest_to_read: usize,
    waits: u64,
    position_copies: u64,
    position_bytes: u64,
    settings: u64,
    compute_calls: u64,
}

impl Job {
    /// The drawing area continues after the stride of the color buffer.
    pub fn is_wide(&self) -> bool {
        self.area.end.0 >= self.stride
    }

    /// A shape must see the pixels of the shapes before it, also in a different band.
    pub fn draws_in_groups(&self) -> bool {
        self.reads_old_colors || self.is_wide()
    }
}

impl Shapes {
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// The number of triangles in the buffer of the GPU.
    pub fn count(&self) -> usize {
        match self {
            Self::Flat(triangles) => triangles.len(),
            Self::Model(model) => model.corners.len() * RESULTS as usize,
        }
    }
}

/// The numbers of the triangles of all models in the buffer. The flat triangles are before them.
fn model_triangles(jobs: &[Job], flat: usize) -> Range<u32> {
    let end: usize = jobs.iter().map(|job| job.shapes.count()).sum();
    flat as u32..end as u32
}

impl Passes {
    pub fn new(device: &Device, geometry: Geometry) -> Result<Self, Error> {
        let blank = Image::new(device, Kind::Color, 1, 1)?;
        blank.upload(&[0; 4])?;
        let usage =
            BufferUsageFlags::GRAPHICS_STORAGE_READ | BufferUsageFlags::COMPUTE_STORAGE_WRITE;
        Ok(Self {
            geometry,
            buffers: Buffers::new(),
            vertices: KeptBuffer::new(usage),
            positions: KeptDownload::default(),
            sampler: device.create_sampler(SamplerCreateInfo::new())?,
            blank,
            reciprocals: reciprocals::table(),
            count: 0,
            fewest_to_read: FEWEST_TO_READ,
            waits: 0,
            position_copies: 0,
            position_bytes: 0,
            settings: 0,
            compute_calls: 0,
        })
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    pub fn waits(&self) -> u64 {
        self.waits
    }

    pub fn position_copies(&self) -> u64 {
        self.position_copies
    }

    pub fn position_bytes(&self) -> u64 {
        self.position_bytes
    }

    pub fn settings(&self) -> u64 {
        self.settings
    }

    pub fn compute_calls(&self) -> u64 {
        self.compute_calls
    }

    pub fn new_buffers(&self) -> u64 {
        self.buffers.made() + self.vertices.made() + self.positions.made()
    }

    /// Draws all jobs in their sequence.
    pub fn draw(
        &mut self,
        device: &Device,
        jobs: &[Job],
        targets: &mut Targets,
    ) -> Result<(), Error> {
        if jobs.is_empty() {
            return Ok(());
        }
        let flat = flat_corners(jobs);
        if read_back::unknown_shapes(jobs) < self.fewest_to_read {
            return submit(device, |command| {
                let vertices = self.vertices(device, command, jobs)?;
                self.record_all(
                    device,
                    command,
                    &pieces(jobs, &flat, None),
                    &vertices,
                    targets,
                )
            });
        }
        let vertices = submit(device, |command| self.vertices(device, command, jobs))?;
        let ranges = read_back::ranges(jobs, &model_triangles(jobs, flat.len()));
        let positions = read_back::read(device, &mut self.positions, &vertices, &ranges)?;
        self.waits += 1;
        self.position_copies += ranges.len() as u64;
        self.position_bytes += ranges.iter().map(|&(_, size)| u64::from(size)).sum::<u64>();
        let pieces = pieces(jobs, &flat, Some(&positions));
        submit(device, |command| {
            self.record_all(device, command, &pieces, &vertices, targets)
        })
    }

    fn record_all(
        &mut self,
        device: &Device,
        command: &CommandBuffer,
        pieces: &[Piece<'_>],
        vertices: &Buffer,
        targets: &mut Targets,
    ) -> Result<(), Error> {
        command.push_fragment_uniform_data(3, &self.reciprocals);
        for share in shares(pieces) {
            self.record(device, command, &share, vertices, targets)?;
        }
        Ok(())
    }

    /// The vertices of all flat triangles, and then those of all models. The positions for the CPU are
    /// at the end.
    fn vertices(
        &mut self,
        device: &Device,
        command: &CommandBuffer,
        jobs: &[Job],
    ) -> Result<Buffer, Error> {
        let shapes = || jobs.iter().map(|job| &job.shapes);
        let flat = shapes().filter_map(|shapes| match shapes {
            Shapes::Flat(triangles) => Some(triangles),
            Shapes::Model(_) => None,
        });
        let models = shapes().filter_map(|shapes| match shapes {
            Shapes::Flat(_) => None,
            Shapes::Model(model) => Some(&**model),
        });
        let models: Vec<&Model> = models.collect();
        let bytes = shapes::bytes(flat.flatten());
        let triangles = model_triangles(jobs, bytes.len() / (3 * VERTEX_SIZE as usize));
        let size = triangles.end * 3 * (VERTEX_SIZE + POSITION_SIZE);
        let buffer = self.vertices.fill(device, &bytes, size)?;
        self.compute_calls += self.geometry.record(
            device,
            command,
            &mut self.buffers,
            &models,
            &buffer,
            &triangles,
        )?;
        Ok(buffer)
    }

    fn record(
        &mut self,
        device: &Device,
        command: &CommandBuffer,
        share: &Share<'_>,
        vertices: &Buffer,
        targets: &mut Targets,
    ) -> Result<(), Error> {
        // A copy is not possible in a render pass.
        if let Some(area) = share.copy {
            targets.copy_colors(device, command, area)?;
        }
        self.count += 1;
        let mut settings = PassSettings::default();
        targets.render(device, command, share.pieces[0].job.has_depth, |pass| {
            pass.bind_vertex_storage_buffers(0, std::slice::from_ref(vertices));
            for piece in share.pieces {
                let old_colors = targets.old_colors().filter(|_| piece.copy.is_some());
                self.draw_piece(device, command, (pass, &mut settings), piece, old_colors);
            }
        })?;
        self.settings += settings.changes();
        Ok(())
    }

    fn draw_piece<'a>(
        &'a self,
        device: &Device,
        command: &CommandBuffer,
        (pass, settings): (&RenderPass, &mut PassSettings<'a>),
        piece: &Piece<'a>,
        old_colors: Option<&'a Image>,
    ) {
        let job = piece.job;
        let distance = piece.band.distance();
        let [x, y] = distance.map(|pixels| f32::from(pixels as u16));
        device.set_viewport(pass, Viewport::new(-x, y, VIEWPORT, VIEWPORT, 0.0, 1.0));
        let to_screen = [distance[0].cast_signed(), -distance[1].cast_signed()];
        let texture = job.sampling.texture.as_ref();
        let images = [texture.map(|texture| &texture.image), old_colors]
            .map(|image| image.unwrap_or(&self.blank));
        if settings.changes_images(images) {
            let bindings = images.map(|image| {
                TextureSamplerBinding::new()
                    .with_texture(image.texture())
                    .with_sampler(&self.sampler)
            });
            pass.bind_fragment_samplers(0, &bindings);
        }
        pass.set_scissor(scissor(piece.area));
        // A copy uses the same place for its settings, so this must be after it.
        command.push_fragment_uniform_data(0, &job.sampling.settings);
        command.push_fragment_uniform_data(2, &to_screen);
        for (pipeline, rules) in &job.steps {
            if settings.changes_pipeline(pipeline) {
                pass.bind_graphics_pipeline(pipeline);
            }
            command.push_fragment_uniform_data(1, rules);
            pass.draw_primitives(piece.triangles.len() * 3, 1, piece.triangles.start * 3, 0);
        }
    }
}

/// Records the commands and gives them to the GPU. After an error, the GPU does none of them.
pub fn submit<T>(
    device: &Device,
    record: impl FnOnce(&CommandBuffer) -> Result<T, Error>,
) -> Result<T, Error> {
    let command = device.acquire_command_buffer()?;
    match record(&command) {
        Ok(result) => {
            command.submit()?;
            Ok(result)
        }
        Err(error) => {
            command.cancel();
            Err(error)
        }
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
