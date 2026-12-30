//! An image on the GPU that the CPU can read.

use crate::{Error, KeptDownload, KeptUpload, transfer};
use sdl3::{
    gpu::{
        CopyPass, Device, SampleCount, Texture, TextureCreateInfo, TextureFormat, TextureRegion,
        TextureTransferInfo, TextureType, TextureUsage, TransferBuffer,
    },
    sys::gpu::{SDL_DownloadFromGPUTexture, SDL_GPUTextureRegion, SDL_GPUTextureTransferInfo},
};

/// Each Vulkan driver permits this size. The largest buffer of the PSP has 1024 x 1024 pixels.
pub const LARGEST_SIDE: u32 = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 8 bits for red, green, blue and alpha.
    Color,
    /// 16 bits. 0 is the smallest depth.
    Depth,
}

impl Kind {
    fn format(self) -> TextureFormat {
        match self {
            Self::Color => TextureFormat::R8g8b8a8Unorm,
            Self::Depth => TextureFormat::D16Unorm,
        }
    }

    /// The bytes of one pixel.
    fn pixel_size(self) -> u32 {
        match self {
            Self::Color => 4,
            Self::Depth => 2,
        }
    }

    fn usage(self) -> TextureUsage {
        match self {
            Self::Color => TextureUsage::COLOR_TARGET | TextureUsage::SAMPLER,
            Self::Depth => TextureUsage::DEPTH_STENCIL_TARGET,
        }
    }
}

/// An image that a render pass can change.
pub struct Image {
    /// This field must be before `device`. Rust releases the fields in this sequence, and a
    /// texture can only be released while its device exists.
    texture: Texture<'static>,
    device: Device,
    kind: Kind,
}

/// An image with a different size is an error.
pub fn examine_size(width: u32, height: u32) -> Result<(), Error> {
    let sides = 1..=LARGEST_SIDE;
    if sides.contains(&width) && sides.contains(&height) {
        Ok(())
    } else {
        Err(Error::Size { width, height })
    }
}

impl Image {
    pub fn new(device: &Device, kind: Kind, width: u32, height: u32) -> Result<Self, Error> {
        examine_size(width, height)?;
        let texture = device.create_texture(
            TextureCreateInfo::new()
                .with_type(TextureType::_2D)
                .with_format(kind.format())
                .with_usage(kind.usage())
                .with_width(width)
                .with_height(height)
                .with_layer_count_or_depth(1)
                .with_num_levels(1)
                .with_sample_count(SampleCount::NoMultiSampling),
        )?;
        Ok(Self {
            texture,
            device: device.clone(),
            kind,
        })
    }

    pub fn texture(&self) -> &Texture<'static> {
        &self.texture
    }

    /// Replaces all pixels. The bytes have the same sequence as in `download`.
    pub fn upload(&self, pixels: &[u8]) -> Result<(), Error> {
        self.upload_with(&mut KeptUpload::default(), pixels)
    }

    /// The same as `upload`, with a buffer that stays.
    pub fn upload_with(&self, kept: &mut KeptUpload, pixels: &[u8]) -> Result<(), Error> {
        if pixels.len() != self.size() as usize {
            return Err(Error::Length(pixels.len()));
        }
        let buffer = kept.fill(&self.device, pixels)?;
        let command = transfer::copy(&self.device, |pass| {
            let (width, height) = (self.texture.width(), self.texture.height());
            let source = TextureTransferInfo::new()
                .with_transfer_buffer(buffer)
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
        self.download_with(&mut KeptDownload::default())
    }

    /// The same as `download`, with a buffer that stays.
    pub fn download_with(&self, kept: &mut KeptDownload) -> Result<Vec<u8>, Error> {
        kept.read(&self.device, self.size(), |pass, buffer| {
            self.copy_to(buffer, pass);
        })
    }

    /// The number of bytes.
    fn size(&self) -> u32 {
        self.texture.width() * self.texture.height() * self.kind.pixel_size()
    }

    /// The buffer must have space for all pixels, and the pass must be active.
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
        // SAFETY: `download_with` is the only caller. The pass is active, and it, the texture and the
        // buffer come from the same device. The region is the full texture. `new` made the texture
        // with the format of `kind`, so a pixel has `pixel_size` bytes, and all pixels have space
        // in the buffer. SDL reads the two structures only during the call.
        unsafe { SDL_DownloadFromGPUTexture(copy.raw(), &raw const source, &raw const destination) }
    }
}
