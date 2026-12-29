//! Calculates the triangles of the draws with a transformation. See docs/design.md#transformation

mod bones;
mod buffers;
mod bytes;
mod curve;
pub mod light;
mod lists;
mod matrix;
mod model;
mod surface;

pub use buffers::Buffers;
pub use model::Model;

use super::{Error, shapes::VERTEX_SIZE};
use bones::write_weights;
use buffers::Storage;
use model::write_point;
use sdl3::gpu::{
    Buffer, CommandBuffer, ComputePass, ComputePipeline, Device, ShaderFormat,
    StorageBufferReadWriteBinding,
};
use std::ops::Range;

/// A cut triangle can have 4 corners.
pub const RESULTS: u32 = 2;
/// The shaders have the same number.
const GROUP_SIZE: u32 = 64;
/// The shapes at the end of the last group have this number. The shader has the same one.
const NO_DRAW: u32 = u32::MAX;
const POINT_SIZE: u32 = 36;
const CLIP_VERTEX_SIZE: u32 = 64;
const TRANSFORMATION_SIZE: usize = 656;

/// The programs that calculate the triangles. They keep no data of a draw.
#[derive(Clone)]
pub struct Geometry {
    bones: ComputePipeline,
    surface: ComputePipeline,
    transform: ComputePipeline,
    clip: ComputePipeline,
}

/// The data of all models has the sequence of the models.
#[derive(Clone, Copy, Default)]
struct Place {
    /// The points from the CPU.
    point: u32,
    /// The points that have weights.
    weight: u32,
    sample: u32,
    /// The vertices of the surfaces. In the buffer, they are after all points.
    surface_vertex: u32,
    vertex: u32,
}

impl Geometry {
    pub fn new(device: &Device) -> Result<Self, Error> {
        let bones = include_bytes!("../../../shaders/bones.comp.spv");
        let surface = include_bytes!("../../../shaders/surface.comp.spv");
        let transform = include_bytes!("../../../shaders/transform.comp.spv");
        let clip = include_bytes!("../../../shaders/clip.comp.spv");
        Ok(Self {
            bones: pipeline(device, bones, 1, 1)?,
            surface: pipeline(device, surface, 1, 1)?,
            transform: pipeline(device, transform, 3, 0)?,
            clip: pipeline(device, clip, 3, 0)?,
        })
    }

    /// Writes `RESULTS` triangles for each triangle of the models. `triangles` has their numbers in
    /// the results, and the positions for the CPU start after the last one. Returns the number of
    /// calls of the shaders.
    pub fn record(
        &self,
        device: &Device,
        command: &CommandBuffer,
        buffers: &mut Buffers,
        models: &[&Model],
        results: &Buffer,
        triangles: &Range<u32>,
    ) -> Result<u64, Error> {
        if models.is_empty() {
            return Ok(0);
        }
        let (places, end) = places(models);
        let models = || models.iter().copied().zip(&places);
        let points = self.points(device, command, buffers, models(), end)?;
        let size = end.vertex * CLIP_VERTEX_SIZE;
        let vertices = buffers.vertices.fill(device, &[], size)?;
        let mut draws = Vec::with_capacity(models().len() * TRANSFORMATION_SIZE);
        for (model, place) in models() {
            let first_point = match model.grid {
                Some(_) => end.point + place.surface_vertex,
                None => place.point,
            };
            let count = model.vertex_count();
            let settings = model.transformation.at(first_point, place.vertex, count);
            settings.write(&mut draws);
        }
        let draws = buffers.transformations.bytes(device, &draws)?;
        let (groups, count) = lists::groups(models().map(|(model, _)| model.vertex_count()));
        let groups = buffers.groups.bytes(device, &groups)?;
        let inputs = [points, draws, groups];
        run(
            device,
            command,
            &self.transform,
            &inputs,
            &vertices,
            |pass| pass.dispatch(count, 1, 1),
        )?;
        let shapes = models().map(|(model, place)| (place.vertex, &model.corners[..]));
        let (shapes, count) = lists::shapes(shapes);
        let shapes = buffers.shapes.bytes(device, &shapes)?;
        let first_position = triangles.end * 3 * VERTEX_SIZE / 4;
        let mut draws = Vec::new();
        for (model, _) in models() {
            model
                .clipping
                .write([triangles.start, first_position], &mut draws);
        }
        let draws = buffers.clippings.bytes(device, &draws)?;
        let inputs = [shapes, vertices, draws];
        run(device, command, &self.clip, &inputs, results, |pass| {
            pass.dispatch(count, 1, 1);
        })?;
        let with_bones = models().filter(|(model, _)| model.bones.is_some()).count();
        let surfaces = models().filter(|(model, _)| model.grid.is_some()).count();
        Ok((2 + with_bones + surfaces) as u64)
    }

    /// The points from the CPU, and then the vertices of all surfaces.
    fn points<'a>(
        &self,
        device: &Device,
        command: &CommandBuffer,
        buffers: &mut Buffers,
        models: impl Iterator<Item = (&'a Model, &'a Place)> + Clone,
        end: Place,
    ) -> Result<Buffer, Error> {
        let mut bytes = Vec::with_capacity((end.point * POINT_SIZE) as usize);
        for point in models.clone().flat_map(|(model, _)| &model.points) {
            write_point(point, &mut bytes);
        }
        let size = (end.point + end.surface_vertex) * POINT_SIZE;
        let points = buffers.points.fill(device, &bytes, size)?;
        self.move_with_bones(
            device,
            command,
            &mut buffers.weights,
            models.clone(),
            &points,
        )?;
        let grids = models.filter_map(|(model, place)| Some((model.grid.as_ref()?, place)));
        let mut samples = Vec::new();
        for sample in grids.clone().flat_map(|(grid, _)| &grid.samples) {
            sample.write(&mut samples);
        }
        if samples.is_empty() {
            return Ok(points);
        }
        let samples = buffers.samples.bytes(device, &samples)?;
        run(
            device,
            command,
            &self.surface,
            &[samples],
            &points,
            |pass| {
                for (grid, place) in grids {
                    let result = end.point + place.surface_vertex;
                    let settings = grid.settings.at(place.sample, place.point, result);
                    dispatch(command, pass, &settings, grid.len());
                }
            },
        )?;
        Ok(points)
    }

    /// Changes the points of the models that have weights.
    fn move_with_bones<'a>(
        &self,
        device: &Device,
        command: &CommandBuffer,
        buffer: &mut Storage,
        models: impl Iterator<Item = (&'a Model, &'a Place)> + Clone,
        points: &Buffer,
    ) -> Result<(), Error> {
        let models = models.filter_map(|(model, place)| Some((model.bones?, &model.points, place)));
        let mut weights = Vec::new();
        for point in models.clone().flat_map(|(_, points, _)| points) {
            write_weights(point, &mut weights);
        }
        if weights.is_empty() {
            return Ok(());
        }
        let weights = buffer.bytes(device, &weights)?;
        run(device, command, &self.bones, &[weights], points, |pass| {
            for (bones, points, place) in models {
                let count = points.len() as u32;
                let settings = bones.at(place.point, place.weight, count);
                dispatch(command, pass, &settings, count);
            }
        })
    }
}

/// The place of each model, and the end of the last one.
fn places(models: &[&Model]) -> (Vec<Place>, Place) {
    let mut end = Place::default();
    let places = models.iter().map(|model| {
        let place = end;
        end.point += model.points.len() as u32;
        if model.bones.is_some() {
            end.weight += model.points.len() as u32;
        }
        end.vertex += model.vertex_count();
        if let Some(grid) = &model.grid {
            end.sample += grid.samples.len() as u32;
            end.surface_vertex += grid.len();
        }
        place
    });
    (places.collect(), end)
}

/// Runs the shader `count` times.
fn dispatch<T>(command: &CommandBuffer, pass: &ComputePass, settings: &T, count: u32) {
    command.push_compute_uniform_data(0, settings);
    pass.dispatch(count.div_ceil(GROUP_SIZE), 1, 1);
}

/// Runs `record` in a compute pass that keeps the other data of the output.
fn run(
    device: &Device,
    command: &CommandBuffer,
    pipeline: &ComputePipeline,
    inputs: &[Buffer],
    output: &Buffer,
    record: impl FnOnce(&ComputePass),
) -> Result<(), Error> {
    let output = StorageBufferReadWriteBinding::new().with_buffer(output);
    let pass = device.begin_compute_pass(command, &[], &[output])?;
    pass.bind_compute_pipeline(pipeline);
    pass.bind_compute_storage_buffers(0, inputs);
    record(&pass);
    device.end_compute_pass(pass);
    Ok(())
}

/// Each shader has one output, and some have a block of settings.
fn pipeline(
    device: &Device,
    code: &[u8],
    inputs: u32,
    settings: u32,
) -> Result<ComputePipeline, Error> {
    let pipeline = device
        .create_compute_pipeline()
        .with_code(ShaderFormat::SPIRV, code)
        .with_entrypoint(c"main")
        .with_readonly_storage_buffers(inputs)
        .with_readwrite_storage_buffers(1)
        .with_uniform_buffers(settings)
        .with_thread_count(GROUP_SIZE, 1, 1)
        .build()?;
    Ok(pipeline)
}
