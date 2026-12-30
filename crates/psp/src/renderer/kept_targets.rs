//! The images of the color buffers and depth buffers. `target_list.rs` has the rules for them.
//! See docs/design.md#kept-targets

use super::{
    Error,
    depth_target::DepthTarget,
    target::Target,
    target_list::{Number, Place},
};
use gpu::{Image, KeptDownload, KeptUpload};
use sdl3::gpu::Device;
use std::collections::HashMap;

#[derive(Default)]
pub struct KeptTargets {
    colors: HashMap<Number, Target>,
    depths: HashMap<Number, DepthTarget>,
    /// The images of the last draw.
    color: Option<Number>,
    depth: Option<Number>,
    uploads: u64,
    write_backs: u64,
    color_upload: KeptUpload,
    depth_upload: KeptUpload,
    /// Each download waits for the GPU, so one buffer is sufficient.
    download: KeptDownload,
}

impl KeptTargets {
    pub fn select(&mut self, color: Number, depth: Option<Number>) {
        self.color = Some(color);
        self.depth = depth.or(self.depth);
    }

    /// The waiting draws change this image.
    pub fn is_selected(&self, number: Number) -> bool {
        [self.color, self.depth].contains(&Some(number))
    }

    /// The color buffer of the last draw.
    pub fn color(&self) -> Option<&Image> {
        self.color.and_then(|number| self.color_with(number))
    }

    pub fn color_with(&self, number: Number) -> Option<&Image> {
        self.colors.get(&number).map(Target::image)
    }

    /// The depth buffer of the last draw that had one.
    pub fn depth(&self) -> Option<&Image> {
        let depth = self.depths.get(&self.depth?)?;
        Some(depth.image())
    }

    /// The bytes are from the memory.
    pub fn add(
        &mut self,
        device: &Device,
        number: Number,
        place: Place,
        bytes: &[u8],
    ) -> Result<(), Error> {
        self.uploads += 1;
        match place {
            Place::Color(place) => {
                let target = Target::new(device, &mut self.color_upload, place, bytes)?;
                self.colors.insert(number, target);
            }
            Place::Depth(place) => {
                let target = DepthTarget::new(device, &mut self.depth_upload, place, bytes)?;
                self.depths.insert(number, target);
            }
        }
        Ok(())
    }

    /// Releases the image, and gives the bytes for the memory. It waits for the GPU.
    pub fn take(&mut self, number: Number) -> Result<Vec<u8>, Error> {
        let kept = &mut self.download;
        let bytes = if let Some(color) = self.colors.remove(&number) {
            color.pixels(kept)?
        } else if let Some(depth) = self.depths.remove(&number) {
            depth.depths(kept)?
        } else {
            return Err(Error::NoImage);
        };
        self.write_backs += 1;
        Ok(bytes)
    }

    pub fn uploads(&self) -> u64 {
        self.uploads
    }

    pub fn write_backs(&self) -> u64 {
        self.write_backs
    }

    pub fn new_buffers(&self) -> u64 {
        self.color_upload.made() + self.depth_upload.made() + self.download.made()
    }
}
