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

/// Which memory `map` gives.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mapping {
    /// The memory with the present data.
    Present,
    /// The same memory, or different memory if the GPU still needs the present data.
    Free,
}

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

pub fn new_buffer(
    device: &Device,
    usage: TransferBufferUsage,
    size: u32,
) -> Result<TransferBuffer, Error> {
    let buffer = device.create_transfer_buffer().with_usage(usage);
    Ok(buffer.with_size(size).build()?)
}

/// Writes the bytes to the start of the buffer. The commands before this call keep the old bytes.
///
/// The `map` of `sdl3` makes a slice from the null pointer when SDL cannot map a buffer.
pub fn write(device: &Device, buffer: &TransferBuffer, bytes: &[u8]) -> Result<(), Error> {
    if bytes.is_empty() || bytes.len() > buffer.len() as usize {
        return Err(Error::Length(bytes.len()));
    }
    let pointer = map(device, buffer, Mapping::Free)?;
    // SAFETY: The buffer has the length of `bytes` or more, and SDL maps all of it. SDL gives
    // memory that the GPU does not use, and it is not a part of `bytes`.
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.as_ptr(), bytes.len()) };
    unmap(device, buffer);
    Ok(())
}

/// Waits for the GPU and returns the bytes that `record` copies into the buffer.
pub fn download(
    device: &Device,
    buffer: &TransferBuffer,
    size: u32,
    record: impl FnOnce(&CopyPass, &TransferBuffer),
) -> Result<Vec<u8>, Error> {
    if size > buffer.len() {
        return Err(Error::Length(size as usize));
    }
    let command = copy(device, |pass| record(pass, buffer))?;
    let fence = command.submit_and_acquire_fence(device)?;
    device.wait_fences(true, &[fence])?;
    read(device, buffer, size)
}

/// The GPU must not use the buffer now, and the buffer must have `size` bytes or more.
fn read(device: &Device, buffer: &TransferBuffer, size: u32) -> Result<Vec<u8>, Error> {
    let pointer = map(device, buffer, Mapping::Present)?;
    // SAFETY: The pointer is not null, and SDL maps the full buffer. `download` is the only
    // caller. It examines the size, and it waits for the GPU, so nothing writes to the bytes. A byte
    // needs no alignment, and each value is correct. The slice ends before the call that unmaps them.
    let bytes = unsafe { slice::from_raw_parts(pointer.as_ptr(), size as usize) }.to_vec();
    unmap(device, buffer);
    Ok(bytes)
}

/// The caller must call `unmap` after its last use of the pointer.
fn map(device: &Device, buffer: &TransferBuffer, mapping: Mapping) -> Result<NonNull<u8>, Error> {
    let cycle = mapping == Mapping::Free;
    // SAFETY: `buffer` comes from `device`, and the two references keep them alive.
    let pointer = unsafe { SDL_MapGPUTransferBuffer(device.raw(), buffer.raw(), cycle) };
    Ok(mapped(pointer)?.cast())
}

/// The buffer must be mapped, and the caller must not use the pointer again.
fn unmap(device: &Device, buffer: &TransferBuffer) {
    // SAFETY: `read` and `write` are the only callers. They map the buffer first, and they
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
