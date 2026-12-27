//! Buffers that stay for the next use. See docs/design.md#kept-buffers

use crate::{Error, new_buffer, transfer};
use sdl3::gpu::{
    Buffer, BufferRegion, BufferUsageFlags, CopyPass, Device, TransferBuffer,
    TransferBufferLocation, TransferBufferUsage,
};

/// The bytes of the largest buffer that stays. A larger one is only for one use.
pub const MOST_KEPT: u32 = 16 << 20;
const SMALLEST: u32 = 4096;

struct Kept<T> {
    buffer: Option<T>,
    made: u64,
}

/// A buffer that gives data to the GPU.
#[derive(Default)]
pub struct KeptUpload(Kept<TransferBuffer>);

/// A buffer that gets data from the GPU.
#[derive(Default)]
pub struct KeptDownload(Kept<TransferBuffer>);

/// A buffer for the shaders.
pub struct KeptBuffer {
    usage: BufferUsageFlags,
    kept: Kept<Buffer>,
    upload: KeptUpload,
}

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self {
            buffer: None,
            made: 0,
        }
    }
}

impl<T> Kept<T> {
    /// Gives the old buffer if it has a correct length. After an error, no buffer stays.
    fn take(
        &mut self,
        size: u32,
        length: fn(&T) -> u32,
        make: impl FnOnce(u32) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let is_correct = |buffer: &T| (size..=MOST_KEPT).contains(&length(buffer));
        if let Some(buffer) = self.buffer.take().filter(is_correct) {
            return Ok(buffer);
        }
        self.made += 1;
        make(capacity(size))
    }
}

impl KeptUpload {
    /// The buffer starts with these bytes. The GPU keeps the bytes of all commands before.
    pub fn fill(&mut self, device: &Device, bytes: &[u8]) -> Result<&TransferBuffer, Error> {
        let size = u32::try_from(bytes.len()).map_err(|_| Error::Length(bytes.len()))?;
        let make = |size| transfer::new_buffer(device, TransferBufferUsage::UPLOAD, size);
        let buffer = self.0.take(size, TransferBuffer::len, make)?;
        transfer::write(device, &buffer, bytes)?;
        Ok(self.0.buffer.insert(buffer))
    }

    /// How many buffers this one needed until now.
    pub fn made(&self) -> u64 {
        self.0.made
    }
}

impl KeptDownload {
    /// Waits for the GPU and returns the bytes that `record` copies into the buffer.
    pub fn read(
        &mut self,
        device: &Device,
        size: u32,
        record: impl FnOnce(&CopyPass, &TransferBuffer),
    ) -> Result<Vec<u8>, Error> {
        let make = |size| transfer::new_buffer(device, TransferBufferUsage::DOWNLOAD, size);
        let buffer = self.0.take(size, TransferBuffer::len, make)?;
        let bytes = transfer::download(device, &buffer, size, record)?;
        self.0.buffer = Some(buffer);
        Ok(bytes)
    }

    /// How many buffers this one needed until now.
    pub fn made(&self) -> u64 {
        self.0.made
    }
}

impl KeptBuffer {
    pub fn new(usage: BufferUsageFlags) -> Self {
        Self {
            usage,
            kept: Kept::default(),
            upload: KeptUpload::default(),
        }
    }

    /// The buffer starts with these bytes. The other bytes have no defined value, and the buffer can
    /// be larger than `size`. The GPU keeps the bytes of all commands before.
    pub fn fill(&mut self, device: &Device, bytes: &[u8], size: u32) -> Result<Buffer, Error> {
        if size == 0 || bytes.len() > size as usize {
            return Err(Error::Length(bytes.len()));
        }
        let make = |size| new_buffer(device, self.usage, &[], size);
        let buffer = self.kept.take(size, Buffer::len, make)?;
        if !bytes.is_empty() {
            let source = self.upload.fill(device, bytes)?;
            let command = transfer::copy(device, |pass| {
                let from = TransferBufferLocation::new().with_transfer_buffer(source);
                let to = BufferRegion::new()
                    .with_buffer(&buffer)
                    .with_size(bytes.len() as u32);
                // The old bytes stay for the commands that use them.
                pass.upload_to_gpu_buffer(from, to, true);
            })?;
            command.submit()?;
        }
        Ok(self.kept.buffer.insert(buffer).clone())
    }

    /// How many buffers this one needed until now, with those for the uploads.
    pub fn made(&self) -> u64 {
        self.kept.made + self.upload.made()
    }
}

/// Sizes that become slowly larger do not need a new buffer each time.
fn capacity(size: u32) -> u32 {
    if size > MOST_KEPT {
        return size;
    }
    size.max(SMALLEST).next_power_of_two()
}
