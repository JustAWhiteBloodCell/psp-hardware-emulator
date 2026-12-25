//! The draws that the GPU does not have yet. See docs/design.md#waiting-draws

use super::{
    geometry::Model,
    passes::{Job, Shapes},
    shapes::VERTEX_SIZE,
    switches::unsupported,
};
use psp_core::fault::Fault;
use std::mem;

/// Each waiting draw can keep a texture on the GPU, so a long list must not collect all its draws.
const MOST_DRAWS: usize = 256;

/// In bytes. Each Vulkan driver permits a buffer of this size.
const LARGEST_BUFFER: usize = 1 << 27;

/// All draws use the same targets.
pub struct Waiting {
    jobs: Vec<Job>,
    sizes: Sizes,
    /// The number has no effect on the pixels. The tests use a smaller one.
    pub largest_buffer: usize,
}

/// The bytes of the largest buffers: the points, the vertices and the result triangles.
type Sizes = [usize; 3];

impl Waiting {
    pub fn new() -> Self {
        Self {
            jobs: Vec::new(),
            sizes: Sizes::default(),
            largest_buffer: LARGEST_BUFFER,
        }
    }

    /// A draw without space for it must wait until the GPU has the draws before it.
    pub fn has_space(&self, shapes: &Shapes) -> Result<bool, Fault> {
        let sizes = sizes(shapes);
        if let Some(&size) = sizes.iter().find(|&&size| size > self.largest_buffer) {
            let what = "a draw that is larger than a buffer of the GPU";
            return Err(unsupported(what, size as u32));
        }
        let is_small = add(self.sizes, sizes)
            .iter()
            .all(|&size| size <= self.largest_buffer);
        Ok(is_small && self.jobs.len() < MOST_DRAWS)
    }

    pub fn add(&mut self, job: Job) {
        self.sizes = add(self.sizes, sizes(&job.shapes));
        self.jobs.push(job);
    }

    pub fn take(&mut self) -> Vec<Job> {
        self.sizes = Sizes::default();
        mem::take(&mut self.jobs)
    }
}

fn sizes(shapes: &Shapes) -> Sizes {
    let results = shapes.count() * 3 * VERTEX_SIZE as usize;
    let [points, vertices] = match shapes {
        Shapes::Flat(_) => [0, 0],
        Shapes::Model(model) => Model::buffer_sizes(model),
    };
    [points, vertices, results]
}

fn add(first: Sizes, second: Sizes) -> Sizes {
    std::array::from_fn(|at| first[at] + second[at])
}
