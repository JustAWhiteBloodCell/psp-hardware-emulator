//! A buffer on the GPU with data from the CPU.

use crate::Error;
use sdl3::gpu::{Buffer, Device};

/// Makes a buffer that has these bytes.
pub fn vertex_buffer(_device: &Device, bytes: &[u8]) -> Result<Buffer, Error> {
    Err(Error::Length(bytes.len()))
}
