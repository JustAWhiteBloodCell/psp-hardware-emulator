//! Calculates the triangles of the draws with a transformation. See docs/design.md#transformation

mod bones;
mod curve;
pub mod light;
mod matrix;
mod model;
mod surface;

pub use model::Model;

use super::Error;
use bones::weight_bytes;
use curve::Sample;
use model::point_bytes;
use sdl3::gpu::{
    Buffer, BufferUsageFlags, CommandBuffer, ComputePass, ComputePipeline, Device, ShaderFormat,
    StorageBufferReadWriteBinding,
};

/// A cut triangle can have 4 corners.
pub const RESULTS: u32 = 2;
/// The shaders have the same number.
const GROUP_SIZE: u32 = 64;
const POINT_SIZE: u32 = 36;
const CLIP_VERTEX_SIZE: u32 = 64;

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
    triangle: u32,
}

impl Geometry {
    pub fn new(device: &Device) -> Result<Self, Error> {
        let bones = include_bytes!("../../../shaders/bones.comp.spv");
        let surface = include_bytes!("../../../shaders/surface.comp.spv");
        let transform = include_bytes!("../../../shaders/transform.comp.spv");
        let clip = include_bytes!("../../../shaders/clip.comp.spv");
        Ok(Self {
            bones: pipeline(device, bones, 1)?,
            surface: pipeline(device, surface, 1)?,
            transform: pipeline(device, transform, 1)?,
            clip: pipeline(device, clip, 2)?,
        })
    }

    /// Writes `RESULTS` triangles for each triangle of the models, after the first `flat`
    /// triangles of the results.
    pub fn record(
        &self,
        device: &Device,
        command: &CommandBuffer,
        models: &[&Model],
        results: &Buffer,
        flat: u32,
    ) -> Result<(), Error> {
        if models.is_empty() {
            return Ok(());
        }
        let (places, end) = places(models);
        let models = || models.iter().copied().zip(&places);
        let points = self.points(device, command, models(), end)?;
        let vertices = storage(device, &[], end.vertex * CLIP_VERTEX_SIZE)?;
        run(
            device,
            command,
            &self.transform,
            &[points],
            &vertices,
            |pass| {
                for (model, place) in models() {
                    let first_point = match model.grid {
                        Some(_) => end.point + place.surface_vertex,
                        None => place.point,
                    };
                    let count = model.vertex_count();
                    let settings = model.transformation.at(first_point, place.vertex, count);
                    dispatch(command, pass, &settings, count);
                }
            },
        )?;
        let corners = models().flat_map(|(model, place)| {
            let corners = model.corners.as_flattened().iter();
            corners.flat_map(|corner| (place.vertex + corner).to_ne_bytes())
        });
        let corners: Vec<u8> = corners.collect();
        let corners = storage(device, &corners, corners.len() as u32)?;
        let inputs = [corners, vertices];
        run(device, command, &self.clip, &inputs, results, |pass| {
            for (model, place) in models() {
                let count = model.corners.len() as u32;
                let result = flat + place.triangle * RESULTS;
                let settings = model.clipping.at(place.triangle, result, count);
                dispatch(command, pass, &settings, count);
            }
        })
    }

    /// The points from the CPU, and then the vertices of all surfaces.
    fn points<'a>(
        &self,
        device: &Device,
        command: &CommandBuffer,
        models: impl Iterator<Item = (&'a Model, &'a Place)> + Clone,
        end: Place,
    ) -> Result<Buffer, Error> {
        let bytes = models.clone().flat_map(|(model, _)| &model.points);
        let bytes: Vec<u8> = bytes.flat_map(point_bytes).collect();
        let size = (end.point + end.surface_vertex) * POINT_SIZE;
        let points = storage(device, &bytes, size)?;
        self.move_with_bones(device, command, models.clone(), &points)?;
        let grids = models.filter_map(|(model, place)| Some((model.grid.as_ref()?, place)));
        let samples = grids.clone().flat_map(|(grid, _)| &grid.samples);
        let samples: Vec<u8> = samples.flat_map(Sample::bytes).collect();
        if samples.is_empty() {
            return Ok(points);
        }
        let samples = storage(device, &samples, samples.len() as u32)?;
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
        models: impl Iterator<Item = (&'a Model, &'a Place)> + Clone,
        points: &Buffer,
    ) -> Result<(), Error> {
        let models = models.filter_map(|(model, place)| Some((model.bones?, &model.points, place)));
        let weighted = models.clone().flat_map(|(_, points, _)| points);
        let weights: Vec<u8> = weighted.flat_map(weight_bytes).collect();
        if weights.is_empty() {
            return Ok(());
        }
        let weights = storage(device, &weights, weights.len() as u32)?;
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
        end.triangle += model.corners.len() as u32;
        place
    });
    (places.collect(), end)
}

/// A buffer that the shaders can read and write. It starts with the bytes.
fn storage(device: &Device, bytes: &[u8], size: u32) -> Result<Buffer, Error> {
    let usage = BufferUsageFlags::COMPUTE_STORAGE_READ | BufferUsageFlags::COMPUTE_STORAGE_WRITE;
    Ok(gpu::new_buffer(device, usage, bytes, size)?)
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

/// Each shader has one block of settings and one output.
fn pipeline(device: &Device, code: &[u8], inputs: u32) -> Result<ComputePipeline, Error> {
    let pipeline = device
        .create_compute_pipeline()
        .with_code(ShaderFormat::SPIRV, code)
        .with_entrypoint(c"main")
        .with_readonly_storage_buffers(inputs)
        .with_readwrite_storage_buffers(1)
        .with_uniform_buffers(1)
        .with_thread_count(GROUP_SIZE, 1, 1)
        .build()?;
    Ok(pipeline)
}
