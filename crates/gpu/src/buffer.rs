//! A buffer on the GPU with data from the CPU.

use crate::{Error, transfer};
use sdl3::gpu::{Buffer, BufferRegion, BufferUsageFlags, Device, TransferBufferLocation};

/// Makes a buffer that starts with these bytes. The other bytes have no defined value.
pub fn new_buffer(
    device: &Device,
    usage: BufferUsageFlags,
    bytes: &[u8],
    size: u32,
) -> Result<Buffer, Error> {
    if size == 0 || bytes.len() > size as usize {
        return Err(Error::Length(bytes.len()));
    }
    let buffer = device
        .create_buffer()
        .with_usage(usage)
        .with_size(size)
        .build()?;
    if !bytes.is_empty() {
        upload(device, &buffer, bytes)?;
    }
    Ok(buffer)
}

fn upload(device: &Device, buffer: &Buffer, bytes: &[u8]) -> Result<(), Error> {
    let source = transfer::upload_buffer(device, bytes)?;
    let command = transfer::copy(device, |pass| {
        let from = TransferBufferLocation::new().with_transfer_buffer(&source);
        let to = BufferRegion::new()
            .with_buffer(buffer)
            .with_size(source.len());
        pass.upload_to_gpu_buffer(from, to, false);
    })?;
    Ok(command.submit()?)
}
