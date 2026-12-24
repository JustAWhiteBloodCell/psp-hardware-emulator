//! An image on the GPU that the CPU can read.

use crate::Error;
use sdl3::{
    gpu::{
        CommandBuffer, CopyPass, Device, SampleCount, Texture, TextureCreateInfo, TextureFormat,
        TextureRegion, TextureTransferInfo, TextureType, TextureUsage, TransferBuffer,
        TransferBufferUsage,
    },
    sys::gpu::{
        SDL_DownloadFromGPUTexture, SDL_GPUTextureRegion, SDL_GPUTextureTransferInfo,
        SDL_MapGPUTransferBuffer, SDL_UnmapGPUTransferBuffer,
    },
};
use std::{
    ffi::c_void,
    ptr::{self, NonNull},
    slice,
};

/// Each Vulkan driver permits this size. The largest buffer of the PSP has 1024 x 1024 pixels.
pub const LARGEST_SIDE: u32 = 4096;
const PIXEL_SIZE: u32 = 4;

/// A color target with 8 bits for red, green, blue and alpha.
pub struct Image {
    /// This field must be before `device`. Rust releases the fields in this sequence, and a
    /// texture can only be released while its device exists.
    texture: Texture<'static>,
    device: Device,
}

impl Image {
    pub fn new(device: &Device, width: u32, height: u32) -> Result<Self, Error> {
        let sides = 1..=LARGEST_SIDE;
        if !sides.contains(&width) || !sides.contains(&height) {
            return Err(Error::Size { width, height });
        }
        let texture = device.create_texture(
            TextureCreateInfo::new()
                .with_type(TextureType::_2D)
                .with_format(TextureFormat::R8g8b8a8Unorm)
                .with_usage(TextureUsage::COLOR_TARGET | TextureUsage::SAMPLER)
                .with_width(width)
                .with_height(height)
                .with_layer_count_or_depth(1)
                .with_num_levels(1)
                .with_sample_count(SampleCount::NoMultiSampling),
        )?;
        Ok(Self {
            texture,
            device: device.clone(),
        })
    }

    pub fn texture(&self) -> &Texture<'static> {
        &self.texture
    }

    /// Replaces all pixels. The bytes have the same sequence as in `download`.
    pub fn upload(&self, rgba: &[u8]) -> Result<(), Error> {
        let buffer = self.transfer_buffer(TransferBufferUsage::UPLOAD)?;
        if rgba.len() != buffer.len() as usize {
            return Err(Error::Length(rgba.len()));
        }
        write(&self.device, &buffer, rgba)?;
        let command = self.copy(|pass| {
            let (width, height) = (self.texture.width(), self.texture.height());
            let source = TextureTransferInfo::new()
                .with_transfer_buffer(&buffer)
                .with_pixels_per_row(width)
                .with_rows_per_layer(height);
            let destination = TextureRegion::new()
                .with_texture(&self.texture)
                .with_width(width)
                .with_height(height)
                .with_depth(1);
            pass.upload_to_gpu_texture(source, destination, false);
        })?;
        Ok(command.submit()?)
    }

    /// Waits for the GPU and returns the pixels, line by line from the top.
    pub fn download(&self) -> Result<Vec<u8>, Error> {
        let buffer = self.transfer_buffer(TransferBufferUsage::DOWNLOAD)?;
        let command = self.copy(|pass| self.copy_to(&buffer, pass))?;
        let fence = command.submit_and_acquire_fence(&self.device)?;
        self.device.wait_fences(true, &[fence])?;
        read(&self.device, &buffer)
    }

    /// A buffer with the size of all pixels.
    fn transfer_buffer(&self, usage: TransferBufferUsage) -> Result<TransferBuffer, Error> {
        let buffer = self
            .device
            .create_transfer_buffer()
            .with_usage(usage)
            .with_size(self.texture.width() * self.texture.height() * PIXEL_SIZE)
            .build()?;
        Ok(buffer)
    }

    /// Runs `record` in a copy pass. The result is ready to submit.
    fn copy(&self, record: impl FnOnce(&CopyPass)) -> Result<CommandBuffer, Error> {
        let command = self.device.acquire_command_buffer()?;
        match self.device.begin_copy_pass(&command) {
            Ok(pass) => {
                record(&pass);
                self.device.end_copy_pass(pass);
                Ok(command)
            }
            Err(error) => {
                command.cancel();
                Err(error.into())
            }
        }
    }

    /// The buffer must have the size of all pixels, and the pass must be active.
    fn copy_to(&self, buffer: &TransferBuffer, copy: &CopyPass) {
        let (width, height) = (self.texture.width(), self.texture.height());
        let source = SDL_GPUTextureRegion {
            texture: self.texture.raw(),
            w: width,
            h: height,
            d: 1,
            ..Default::default()
        };
        let destination = SDL_GPUTextureTransferInfo {
            transfer_buffer: buffer.raw(),
            pixels_per_row: width,
            rows_per_layer: height,
            ..Default::default()
        };
        // SAFETY: `download` is the only caller. The pass is active, and it, the texture and the
        // buffer come from the same device. The region is the full texture. Each pixel has
        // `PIXEL_SIZE` bytes, so the pixels have the size of the buffer. SDL reads the two
        // structures only during the call.
        unsafe { SDL_DownloadFromGPUTexture(copy.raw(), &raw const source, &raw const destination) }
    }
}

/// The GPU must not use the buffer now.
fn read(device: &Device, buffer: &TransferBuffer) -> Result<Vec<u8>, Error> {
    let pointer = map(device, buffer)?;
    // SAFETY: The pointer is not null, and SDL maps all `len` bytes of the buffer. A byte needs no
    // alignment, and each value is correct. The wait for the fence is complete, so nothing writes
    // to the bytes. The slice ends before the call that unmaps them.
    let bytes = unsafe { slice::from_raw_parts(pointer.as_ptr(), buffer.len() as usize) }.to_vec();
    unmap(device, buffer);
    Ok(bytes)
}

/// The bytes must have the length of the buffer, and the GPU must not use the buffer now.
///
/// The `map` of `sdl3` makes a slice from the null pointer when SDL cannot map a buffer.
fn write(device: &Device, buffer: &TransferBuffer, bytes: &[u8]) -> Result<(), Error> {
    let pointer = map(device, buffer)?;
    // SAFETY: `upload` is the only caller, and it compares the two lengths. SDL maps all bytes of
    // the buffer. The mapped memory belongs to the driver, so it is not a part of `bytes`.
    unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), pointer.as_ptr(), bytes.len()) };
    unmap(device, buffer);
    Ok(())
}

/// The caller must call `unmap` after its last use of the pointer.
fn map(device: &Device, buffer: &TransferBuffer) -> Result<NonNull<u8>, Error> {
    // SAFETY: `buffer` comes from `device`, and the two references keep them alive.
    let pointer = unsafe { SDL_MapGPUTransferBuffer(device.raw(), buffer.raw(), false) };
    Ok(mapped(pointer)?.cast())
}

/// The buffer must be mapped, and the caller must not use the pointer again.
fn unmap(device: &Device, buffer: &TransferBuffer) {
    // SAFETY: `read` and `write` are the only callers. They map the buffer first, and they do not
    // use its bytes after this call.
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
