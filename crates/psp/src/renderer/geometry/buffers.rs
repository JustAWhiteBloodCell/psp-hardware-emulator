//! The buffers of the compute shaders. They stay for the next draws. See docs/design.md#kept-buffers

use super::Error;
use gpu::KeptBuffer;
use sdl3::gpu::{Buffer, BufferUsageFlags, Device};

/// One buffer for each purpose, because one group of draws uses all of them together.
pub struct Buffers {
    pub points: Storage,
    pub weights: Storage,
    pub samples: Storage,
    pub vertices: Storage,
    pub transformations: Storage,
    pub groups: Storage,
    pub shapes: Storage,
    pub clippings: Storage,
}

/// A buffer that the shaders can read and write.
pub struct Storage(KeptBuffer);

impl Buffers {
    pub fn new() -> Self {
        Self {
            points: Storage::new(),
            weights: Storage::new(),
            samples: Storage::new(),
            vertices: Storage::new(),
            transformations: Storage::new(),
            groups: Storage::new(),
            shapes: Storage::new(),
            clippings: Storage::new(),
        }
    }

    /// How many buffers were necessary until now.
    pub fn made(&self) -> u64 {
        let all = [
            &self.points,
            &self.weights,
            &self.samples,
            &self.vertices,
            &self.transformations,
            &self.groups,
            &self.shapes,
            &self.clippings,
        ];
        all.map(|storage| storage.0.made()).iter().sum()
    }
}

impl Storage {
    fn new() -> Self {
        let usage =
            BufferUsageFlags::COMPUTE_STORAGE_READ | BufferUsageFlags::COMPUTE_STORAGE_WRITE;
        Self(KeptBuffer::new(usage))
    }

    /// The buffer starts with the bytes. The other bytes have no defined value.
    pub fn fill(&mut self, device: &Device, bytes: &[u8], size: u32) -> Result<Buffer, Error> {
        Ok(self.0.fill(device, bytes, size)?)
    }

    pub fn bytes(&mut self, device: &Device, bytes: &[u8]) -> Result<Buffer, Error> {
        self.fill(device, bytes, bytes.len() as u32)
    }

    pub fn words(
        &mut self,
        device: &Device,
        words: impl Iterator<Item = u32>,
    ) -> Result<Buffer, Error> {
        let bytes: Vec<u8> = words.flat_map(u32::to_ne_bytes).collect();
        self.bytes(device, &bytes)
    }
}
