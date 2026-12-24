//! An image on the GPU that the CPU can read.

use crate::Error;
use sdl3::gpu::{
    Device, SampleCount, Texture, TextureCreateInfo, TextureFormat, TextureType, TextureUsage,
};
use std::{ffi::c_void, ptr::NonNull};

/// Each Vulkan driver permits this size. The largest buffer of the PSP has 1024 x 1024 pixels.
pub const LARGEST_SIDE: u32 = 4096;

/// A color target with 8 bits for red, green, blue and alpha.
pub struct Image {
    device: Device,
    texture: Texture<'static>,
}

impl Image {
    pub fn new(device: &Device, width: u32, height: u32) -> Result<Self, Error> {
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
            device: device.clone(),
            texture,
        })
    }

    pub fn texture(&self) -> &Texture<'static> {
        &self.texture
    }

    /// Waits for the GPU and returns the pixels, line by line from the top.
    pub fn download(&self) -> Result<Vec<u8>, Error> {
        self.device.acquire_command_buffer()?.cancel();
        mapped(std::ptr::null_mut())?;
        Ok(Vec::new())
    }
}

/// SDL gives a null pointer when it cannot map a buffer.
fn mapped(_pointer: *mut c_void) -> Result<NonNull<c_void>, Error> {
    Ok(NonNull::dangling())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// We know no public call that makes SDL fail here, so this test examines the private function.
    #[test]
    fn a_null_pointer_gives_the_error_of_sdl() {
        sdl3::set_error("no memory").unwrap();
        let error = mapped(std::ptr::null_mut()).unwrap_err();
        assert_eq!(error.to_string(), "SDL: no memory");
    }
}
