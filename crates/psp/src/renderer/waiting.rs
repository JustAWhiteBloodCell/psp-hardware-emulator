//! The draws that the GPU does not have yet. See docs/design.md#waiting-draws

use super::{
    geometry::Model,
    passes::{Job, Shapes},
    sampling::{Decoded, Sampling},
    shapes::{POSITION_SIZE, VERTEX_SIZE},
    switches::unsupported,
};
use psp_core::fault::Fault;
use std::{collections::HashSet, mem, rc::Rc};

/// Each draw adds a maximum of one group to a call of a compute shader, and a call has a limit.
/// See docs/design.md#waiting-draws
const MOST_DRAWS: usize = 1 << 14;

/// The waiting draws keep their images on the GPU, so a long list must not collect all its draws.
const MOST_IMAGE_BYTES: usize = 64 << 20;

/// In bytes. Each Vulkan driver permits a buffer of this size.
pub const LARGEST_BUFFER: usize = 1 << 27;

/// Such a draw never has space.
pub fn examine_size(shapes: &Shapes, largest_buffer: usize) -> Result<(), Fault> {
    let what = "a draw that is larger than a buffer of the GPU";
    match sizes(shapes).iter().find(|&&size| size > largest_buffer) {
        Some(&size) => Err(unsupported(what, size as u32)),
        None => Ok(()),
    }
}

/// All draws use the same targets.
pub struct Waiting {
    jobs: Vec<Job>,
    sizes: Sizes,
    images: Images,
    /// The number has no effect on the pixels. The tests use a smaller one.
    pub largest_buffer: usize,
    /// The same is true for these numbers.
    pub most_draws: usize,
    pub most_image_bytes: usize,
}

/// The different images of the waiting draws. A waiting draw keeps its image, so the address of an
/// image stays its name.
#[derive(Default)]
struct Images {
    names: HashSet<*const Decoded>,
    bytes: usize,
}

/// The bytes of the largest buffers: the points, the vertices and the result triangles.
type Sizes = [usize; 3];

impl Waiting {
    pub fn new() -> Self {
        Self {
            jobs: Vec::new(),
            sizes: Sizes::default(),
            images: Images::default(),
            largest_buffer: LARGEST_BUFFER,
            most_draws: MOST_DRAWS,
            most_image_bytes: MOST_IMAGE_BYTES,
        }
    }

    /// A draw without space for it must wait until the GPU has the draws before it.
    pub fn has_space(&self, shapes: &Shapes, sampling: &Sampling) -> bool {
        let sizes = sizes(shapes);
        let is_small = add(self.sizes, sizes)
            .iter()
            .all(|&size| size <= self.largest_buffer);
        let bytes = self.images.bytes_with(sampling);
        let has_images =
            bytes == self.images.bytes || self.images.bytes == 0 || bytes <= self.most_image_bytes;
        is_small && has_images && self.jobs.len() < self.most_draws
    }

    pub fn add(&mut self, job: Job) {
        self.sizes = add(self.sizes, sizes(&job.shapes));
        self.images.add(&job.sampling);
        self.jobs.push(job);
    }

    pub fn take(&mut self) -> Vec<Job> {
        self.sizes = Sizes::default();
        self.images = Images::default();
        mem::take(&mut self.jobs)
    }
}

impl Images {
    /// The bytes with one more draw.
    fn bytes_with(&self, sampling: &Sampling) -> usize {
        let image = sampling.texture.as_ref();
        let new = image.filter(|image| !self.names.contains(&Rc::as_ptr(image)));
        self.bytes + new.map_or(0, |image| image.bytes)
    }

    fn add(&mut self, sampling: &Sampling) {
        self.bytes = self.bytes_with(sampling);
        self.names.extend(sampling.texture.as_ref().map(Rc::as_ptr));
    }
}

/// The bytes of the largest buffer for these shapes.
pub fn largest_size(shapes: &Shapes) -> usize {
    sizes(shapes).into_iter().max().unwrap_or(0)
}

fn sizes(shapes: &Shapes) -> Sizes {
    let results = shapes.count() * 3 * (VERTEX_SIZE + POSITION_SIZE) as usize;
    let [points, vertices] = match shapes {
        Shapes::Flat(_) => [0, 0],
        Shapes::Model(model) => Model::buffer_sizes(model),
    };
    [points, vertices, results]
}

fn add(first: Sizes, second: Sizes) -> Sizes {
    std::array::from_fn(|at| first[at] + second[at])
}
