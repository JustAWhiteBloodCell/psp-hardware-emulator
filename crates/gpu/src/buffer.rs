//! A buffer on the GPU with data from the CPU.

use crate::{Error, KeptDownload, KeptUpload, transfer};
use sdl3::{
    gpu::{
        Buffer, BufferRegion, BufferUsageFlags, CopyPass, Device, TransferBuffer,
        TransferBufferLocation,
    },
    sys::gpu::{SDL_DownloadFromGPUBuffer, SDL_GPUBufferRegion, SDL_GPUTransferBufferLocation},
};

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
    let mut kept = KeptUpload::default();
    let source = kept.fill(device, bytes)?;
    let command = transfer::copy(device, |pass| {
        let from = TransferBufferLocation::new().with_transfer_buffer(source);
        let to = BufferRegion::new()
            .with_buffer(buffer)
            .with_size(bytes.len() as u32);
        pass.upload_to_gpu_buffer(from, to, false);
    })?;
    Ok(command.submit()?)
}

/// Waits for the GPU and returns the bytes of all ranges, one range after the other. Each range has a
/// start and a size.
pub fn read_buffer(
    device: &Device,
    kept: &mut KeptDownload,
    buffer: &Buffer,
    ranges: &[(u32, u32)],
) -> Result<Vec<u8>, Error> {
    let mut size = 0_u32;
    for &(start, length) in ranges {
        let is_inside = start
            .checked_add(length)
            .is_some_and(|end| end <= buffer.len());
        size = match size.checked_add(length) {
            Some(size) if is_inside && length > 0 => size,
            _ => return Err(Error::Length(length as usize)),
        };
    }
    if size == 0 {
        return Err(Error::Length(0));
    }
    kept.read(device, size, |pass, destination| {
        let mut offset = 0;
        for &range in ranges {
            copy_range(pass, buffer, range, destination, offset);
            offset += range.1;
        }
    })
}

/// The range must be in the buffer, and the destination must have space for it after `offset`.
fn copy_range(
    pass: &CopyPass,
    buffer: &Buffer,
    (start, size): (u32, u32),
    destination: &TransferBuffer,
    offset: u32,
) {
    let source = SDL_GPUBufferRegion {
        buffer: buffer.raw(),
        offset: start,
        size,
    };
    let destination = SDL_GPUTransferBufferLocation {
        transfer_buffer: destination.raw(),
        offset,
    };
    // SAFETY: `read_buffer` is the only caller. The pass is active, and it and the two buffers come
    // from the same device. `read_buffer` examines each range, and the destination has the size of
    // all of them. SDL reads the two structures only during the call.
    unsafe { SDL_DownloadFromGPUBuffer(pass.raw(), &raw const source, &raw const destination) }
}
