//! An image on the GPU that the CPU can read.

use crate::{Error, transfer};
use sdl3::{
    gpu::{
        CopyPass, Device, SampleCount, Texture, TextureCreateInfo, TextureFormat, TextureRegion,
        TextureTransferInfo, TextureType, TextureUsage, TransferBuffer, TransferBufferUsage,
    },
    sys::gpu::{SDL_DownloadFromGPUTexture, SDL_GPUTextureRegion, SDL_GPUTextureTransferInfo},
};

/// Each Vulkan driver permits this size. The largest buffer of the PSP has 1024 x 1024 pixels.
pub const LARGEST_SIDE: u32 = 4096;
const PIXEL_SIZE: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 8 bits for red, green, blue and alpha.
    Color,
    /// 16 bits. 0 is the smallest depth.
    Depth,
}

/// An image that a render pass can change.
pub struct Image {
    /// This field must be before `device`. Rust releases the fields in this sequence, and a
    /// texture can only be released while its device exists.
    texture: Texture<'static>,
    device: Device,
}

impl Image {
    pub fn new(device: &Device, _kind: Kind, width: u32, height: u32) -> Result<Self, Error> {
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
        if rgba.len() != self.size() as usize {
            return Err(Error::Length(rgba.len()));
        }
        let buffer = transfer::upload_buffer(&self.device, rgba)?;
        let command = transfer::copy(&self.device, |pass| {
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
        let buffer = self
            .device
            .create_transfer_buffer()
            .with_usage(TransferBufferUsage::DOWNLOAD)
            .with_size(self.size())
            .build()?;
        let command = transfer::copy(&self.device, |pass| self.copy_to(&buffer, pass))?;
        let fence = command.submit_and_acquire_fence(&self.device)?;
        self.device.wait_fences(true, &[fence])?;
        transfer::read(&self.device, &buffer)
    }

    /// The number of bytes.
    fn size(&self) -> u32 {
        self.texture.width() * self.texture.height() * PIXEL_SIZE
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
