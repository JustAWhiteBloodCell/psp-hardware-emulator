//! The memory that the CPU and the GPU can use.

use crate::Error;
use sdl3::{
    gpu::{CommandBuffer, CopyPass, Device, TransferBuffer, TransferBufferUsage},
    sys::gpu::{SDL_MapGPUTransferBuffer, SDL_UnmapGPUTransferBuffer},
};
use std::{
    ffi::c_void,
    ptr::{self, NonNull},
    slice,
};

/// Runs `record` in a copy pass. The result is ready to submit.
pub fn copy(device: &Device, record: impl FnOnce(&CopyPass)) -> Result<CommandBuffer, Error> {
    let command = device.acquire_command_buffer()?;
    match device.begin_copy_pass(&command) {
        Ok(pass) => {
            record(&pass);
            device.end_copy_pass(pass);
            Ok(command)
        }
        Err(error) => {
            command.cancel();
            Err(error.into())
        }
    }
}

/// Makes a buffer that has these bytes.
///
/// The `map` of `sdl3` makes a slice from the null pointer when SDL cannot map a buffer.
pub fn upload_buffer(device: &Device, bytes: &[u8]) -> Result<TransferBuffer, Error> {
    let length = Error::Length(bytes.len());
    let size = match u32::try_from(bytes.len()) {
        Ok(size) if size > 0 => size,
        _ => return Err(length),
    };
    let buffer = device
        .create_transfer_buffer()
        .with_usage(TransferBufferUsage::UPLOAD)
        .with_size(size)
        .build()?;
    let pointer = map(device, &buffer)?;
    // SAFETY: The buffer has the length of `bytes`, and SDL maps all of it. The buffer is new, so
    // the GPU does not use it, and its memory is not a part of `bytes`.
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.as_ptr(), bytes.len()) };
    unmap(device, &buffer);
    Ok(buffer)
}

/// Waits for the GPU and returns the bytes that `record` copies into the buffer.
pub fn download(
    device: &Device,
    size: u32,
    record: impl FnOnce(&CopyPass, &TransferBuffer),
) -> Result<Vec<u8>, Error> {
    let buffer = device
        .create_transfer_buffer()
        .with_usage(TransferBufferUsage::DOWNLOAD)
        .with_size(size)
        .build()?;
    let command = copy(device, |pass| record(pass, &buffer))?;
    let fence = command.submit_and_acquire_fence(device)?;
    device.wait_fences(true, &[fence])?;
    read(device, &buffer)
}

/// The GPU must not use the buffer now.
fn read(device: &Device, buffer: &TransferBuffer) -> Result<Vec<u8>, Error> {
    let pointer = map(device, buffer)?;
    // SAFETY: The pointer is not null, and SDL maps all `len` bytes of the buffer. A byte needs no
    // alignment, and each value is correct. `download` is the only caller, and it waits for
    // the GPU, so nothing writes to the bytes. The slice ends before the call that unmaps them.
    let bytes = unsafe { slice::from_raw_parts(pointer.as_ptr(), buffer.len() as usize) }.to_vec();
    unmap(device, buffer);
    Ok(bytes)
}

/// The caller must call `unmap` after its last use of the pointer.
fn map(device: &Device, buffer: &TransferBuffer) -> Result<NonNull<u8>, Error> {
    // SAFETY: `buffer` comes from `device`, and the two references keep them alive.
    let pointer = unsafe { SDL_MapGPUTransferBuffer(device.raw(), buffer.raw(), false) };
    Ok(mapped(pointer)?.cast())
}

/// The buffer must be mapped, and the caller must not use the pointer again.
fn unmap(device: &Device, buffer: &TransferBuffer) {
    // SAFETY: `read` and `upload_buffer` are the only callers. They map the buffer first, and they
    // do not use its bytes after this call.
    unsafe { SDL_UnmapGPUTransferBuffer(device.raw(), buffer.raw()) }
}

/// SDL gives a null pointer when it cannot map a buffer.
fn mapped(pointer: *mut c_void) -> Result<NonNull<c_void>, Error> {
    NonNull::new(pointer).ok_or_else(|| sdl3::get_error().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// We know no public call that makes SDL fail here, so this test examines the private function.
    #[test]
    fn a_null_pointer_gives_the_error_of_sdl() {
        sdl3::set_error("no memory").unwrap();
        let error = mapped(ptr::null_mut()).unwrap_err();
        assert_eq!(error.to_string(), "SDL: no memory");
    }
}
