//! A buffer on the GPU with data from the CPU.

use crate::{Error, transfer};
use sdl3::gpu::{Buffer, BufferRegion, BufferUsageFlags, Device, TransferBufferLocation};

/// Makes a buffer that has these bytes.
pub fn vertex_buffer(device: &Device, bytes: &[u8]) -> Result<Buffer, Error> {
    let source = transfer::upload_buffer(device, bytes)?;
    let buffer = device
        .create_buffer()
        .with_usage(BufferUsageFlags::VERTEX)
        .with_size(source.len())
        .build()?;
    let command = transfer::copy(device, |pass| {
        let from = TransferBufferLocation::new().with_transfer_buffer(&source);
        let to = BufferRegion::new()
            .with_buffer(&buffer)
            .with_size(source.len());
        pass.upload_to_gpu_buffer(from, to, false);
    })?;
    command.submit()?;
    Ok(buffer)
}
