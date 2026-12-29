//! Reads the positions of the triangles that the GPU calculated. See docs/design.md#old-colors

use super::{
    Error,
    groups::Corners,
    passes::{Job, Shapes},
    shapes::{POSITION_SIZE, VERTEX_SIZE},
};
use gpu::KeptDownload;
use sdl3::gpu::{Buffer, Device};
use std::ops::Range;

/// The CPU waits only if this number of shapes or more needs a copy of the old colors. Without the
/// positions, each of them has its own render pass.
pub const FEWEST_TO_READ: usize = 8;

const TRIANGLE_SIZE: u32 = 3 * POSITION_SIZE;

/// The number of shapes that need a copy and have positions that the CPU does not know.
pub fn unknown_shapes(jobs: &[Job]) -> usize {
    let models = jobs.iter().filter(|job| needs_positions(job));
    let shapes = models.map(|job| match &job.shapes {
        Shapes::Flat(_) => 0,
        Shapes::Model(model) => model.corners.len(),
    });
    shapes.sum()
}

pub fn needs_positions(job: &Job) -> bool {
    job.draws_in_groups() && matches!(job.shapes, Shapes::Model(_))
}

/// The bytes with the positions of the jobs that need them, in the sequence of the jobs. Each range has
/// a start and a size. `triangles` has the numbers of the triangles of all models in the buffer. The
/// positions start after the last vertex.
pub fn ranges(jobs: &[Job], triangles: &Range<u32>) -> Vec<(u32, u32)> {
    let mut start = triangles.end * 3 * VERTEX_SIZE + triangles.start * TRIANGLE_SIZE;
    let mut ranges = Vec::new();
    for job in jobs {
        if let Shapes::Model(_) = job.shapes {
            let size = job.shapes.count() as u32 * TRIANGLE_SIZE;
            if needs_positions(job) {
                add(&mut ranges, (start, size));
            }
            start += size;
        }
    }
    ranges
}

/// Each range needs a copy command, so adjacent jobs share one.
/// See docs/design.md#positions-from-the-gpu
fn add(ranges: &mut Vec<(u32, u32)>, (start, size): (u32, u32)) {
    match ranges.last_mut() {
        Some(last) if last.0 + last.1 == start => last.1 += size,
        _ => ranges.push((start, size)),
    }
}

/// Waits for the GPU. The result has the triangles of all ranges.
pub fn read(
    device: &Device,
    kept: &mut KeptDownload,
    vertices: &Buffer,
    ranges: &[(u32, u32)],
) -> Result<Vec<Corners>, Error> {
    let bytes = gpu::read_buffer(device, kept, vertices, ranges)?;
    let positions = bytes.as_chunks().0.iter().map(|&bytes| position(bytes));
    let positions = positions.collect::<Vec<_>>();
    Ok(positions.as_chunks().0.to_vec())
}

/// X and Y.
fn position(bytes: [u8; POSITION_SIZE as usize]) -> [f64; 2] {
    let numbers = bytes.as_chunks().0;
    [numbers[0], numbers[1]].map(|number| f32::from_ne_bytes(number).into())
}
