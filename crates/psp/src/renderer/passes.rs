//! Draws many jobs with one command buffer and few render passes.
//! See docs/design.md#waiting-draws

use super::{
    Error,
    geometry::{Geometry, Model, RESULTS},
    groups,
    rules::Rules,
    sampling::Sampling,
    shapes::{self, Triangle, VERTEX_SIZE},
    targets::Targets,
};
use gpu::{Image, Kind};
use psp_core::graphics_engine::state::Area;
use sdl3::{
    gpu::{
        Buffer, BufferBinding, BufferUsageFlags, CommandBuffer, Device, GraphicsPipeline,
        RenderPass, Sampler, SamplerCreateInfo, TextureSamplerBinding, Viewport,
    },
    rect::Rect,
};
use std::{iter, ops::Range};

/// The range of the screen coordinates. The vertex shader has the same number.
const VIEWPORT: f32 = 1024.0;

/// One draw of the PSP after all calculations of the CPU.
pub struct Job {
    pub shapes: Shapes,
    /// The GPU does these steps for each group of triangles.
    pub steps: Vec<(GraphicsPipeline, Rules)>,
    pub sampling: Sampling,
    pub area: Area,
    pub reads_old_colors: bool,
    pub has_depth: bool,
}

pub enum Shapes {
    /// Triangles in screen coordinates.
    Flat(Vec<Triangle>),
    Model(Box<Model>),
}

/// Triangles of a job that the GPU can draw without a new copy of the colors.
struct Piece<'a> {
    job: &'a Job,
    /// The position in the triangles of all jobs.
    triangles: Range<usize>,
    /// The shader reads the colors of this area from before the piece.
    copy: Option<Area>,
}

pub struct Passes {
    geometry: Geometry,
    /// The shader reads single texels, so the settings of the sampler have no effect.
    sampler: Sampler,
    /// The shader always needs its images. This one is for a draw that does not use them.
    blank: Image,
    count: u64,
}

impl Shapes {
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// The number of triangles in the buffer of the GPU.
    fn count(&self) -> usize {
        match self {
            Self::Flat(triangles) => triangles.len(),
            Self::Model(model) => model.corners.len() * RESULTS as usize,
        }
    }
}

impl Passes {
    pub fn new(device: &Device) -> Result<Self, Error> {
        let blank = Image::new(device, Kind::Color, 1, 1)?;
        blank.upload(&[0; 4])?;
        Ok(Self {
            geometry: Geometry::new(device)?,
            sampler: device.create_sampler(SamplerCreateInfo::new())?,
            blank,
            count: 0,
        })
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    /// Draws all jobs in their sequence.
    pub fn draw(
        &mut self,
        device: &Device,
        jobs: &[Job],
        targets: &mut Targets,
    ) -> Result<(), Error> {
        let pieces = pieces(jobs);
        if pieces.is_empty() {
            return Ok(());
        }
        let command = device.acquire_command_buffer()?;
        let result = self.record_all(device, &command, jobs, &pieces, targets);
        if let Err(error) = result {
            command.cancel();
            return Err(error);
        }
        Ok(command.submit()?)
    }

    fn record_all(
        &mut self,
        device: &Device,
        command: &CommandBuffer,
        jobs: &[Job],
        pieces: &[Piece<'_>],
        targets: &mut Targets,
    ) -> Result<(), Error> {
        let vertices = self.vertices(device, command, jobs)?;
        for pieces in pieces.chunk_by(share_a_pass) {
            self.record(device, command, pieces, &vertices, targets)?;
        }
        Ok(())
    }

    /// The vertices of all flat triangles, and then those of all models.
    fn vertices(
        &self,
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
        let usage = BufferUsageFlags::VERTEX | BufferUsageFlags::COMPUTE_STORAGE_WRITE;
        let count: usize = shapes().map(Shapes::count).sum();
        let buffer = gpu::new_buffer(device, usage, &bytes, count as u32 * 3 * VERTEX_SIZE)?;
        let flat = bytes.len() as u32 / (3 * VERTEX_SIZE);
        self.geometry
            .record(device, command, &models, &buffer, flat)?;
        Ok(buffer)
    }

    /// Only the first piece can need a copy.
    fn record(
        &mut self,
        device: &Device,
        command: &CommandBuffer,
        pieces: &[Piece<'_>],
        vertices: &Buffer,
        targets: &mut Targets,
    ) -> Result<(), Error> {
        if let Some(area) = pieces[0].copy {
            targets.copy_colors(device, command, area)?;
        }
        self.count += 1;
        targets.render(device, command, pieces[0].job.has_depth, |pass| {
            device.set_viewport(pass, Viewport::new(0.0, 0.0, VIEWPORT, VIEWPORT, 0.0, 1.0));
            pass.bind_vertex_buffers(0, &[BufferBinding::new().with_buffer(vertices)]);
            for piece in pieces {
                let old_colors = targets.old_colors().filter(|_| piece.copy.is_some());
                self.draw_piece(command, pass, piece, old_colors);
            }
        })
    }

    fn draw_piece(
        &self,
        command: &CommandBuffer,
        pass: &RenderPass,
        piece: &Piece<'_>,
        old_colors: Option<&Image>,
    ) {
        let job = piece.job;
        let images = [job.sampling.image.as_ref(), old_colors].map(|image| {
            TextureSamplerBinding::new()
                .with_texture(image.unwrap_or(&self.blank).texture())
                .with_sampler(&self.sampler)
        });
        pass.set_scissor(scissor(job.area));
        // A copy uses the same place for its settings, so this must be after it.
        command.push_fragment_uniform_data(0, &job.sampling.settings);
        for (pipeline, rules) in &job.steps {
            pass.bind_graphics_pipeline(pipeline);
            pass.bind_fragment_samplers(0, &images);
            command.push_fragment_uniform_data(1, rules);
            pass.draw_primitives(piece.triangles.len() * 3, 1, piece.triangles.start * 3, 0);
        }
    }
}

/// A copy is not possible in a render pass, and a pass always has the same images.
fn share_a_pass(first: &Piece<'_>, second: &Piece<'_>) -> bool {
    second.copy.is_none() && first.job.has_depth == second.job.has_depth
}

/// The buffer has the flat triangles first and then the models.
fn pieces(jobs: &[Job]) -> Vec<Piece<'_>> {
    let flat = jobs.iter().filter_map(|job| match &job.shapes {
        Shapes::Flat(triangles) => Some(triangles.len()),
        Shapes::Model(_) => None,
    });
    let (mut next_flat, mut next_model) = (0, flat.sum());
    let mut pieces = Vec::new();
    for job in jobs {
        let (start, groups) = match &job.shapes {
            Shapes::Flat(triangles) => (&mut next_flat, flat_groups(job, triangles)),
            Shapes::Model(_) => (&mut next_model, model_groups(job)),
        };
        pieces.extend(groups.into_iter().map(|(group, area)| Piece {
            job,
            triangles: *start + group.start..*start + group.end,
            copy: job.reads_old_colors.then_some(area),
        }));
        *start += job.shapes.count();
    }
    pieces
}

/// The groups with pixels, and the area of each one.
fn flat_groups(job: &Job, triangles: &[Triangle]) -> Vec<(Range<usize>, Area)> {
    let groups = if job.reads_old_colors {
        groups::groups(triangles)
    } else {
        iter::once(0..triangles.len()).collect()
    };
    let groups = groups.into_iter();
    groups
        .filter_map(|group| {
            let area = groups::covered_area(&triangles[group.clone()], job.area)?;
            Some((group, area))
        })
        .collect()
}

/// The CPU does not know the positions, so each triangle of the model is a group with the full
/// area. See docs/design.md#old-colors
fn model_groups(job: &Job) -> Vec<(Range<usize>, Area)> {
    let size = if job.reads_old_colors {
        RESULTS as usize
    } else {
        job.shapes.count().max(1)
    };
    let starts = (0..job.shapes.count()).step_by(size);
    starts
        .map(|start| (start..start + size, job.area))
        .collect()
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
