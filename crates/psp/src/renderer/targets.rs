//! The color buffer and the depth buffer that the GPU has now.

use super::{
    Error,
    depth_target::{self, DepthTarget},
    target::{self, Part, Target},
};
use gpu::{Image, KeptDownload, KeptUpload, Kind};
use psp_core::{
    closed_memory::have_common_byte,
    graphics_engine::{
        renderer::ALL,
        state::{Area, ColorBuffer, DepthBuffer},
    },
    memory::Memory,
};
use sdl3::gpu::{
    BlitInfo, ColorTargetInfo, CommandBuffer, DepthStencilTargetInfo, Device, Filter, LoadOp,
    RenderPass, StoreOp,
};
use std::ops::Range;

/// The memory does not have the new pixels. The two images have the same size.
#[derive(Default)]
pub struct Targets {
    color: Option<Target>,
    depth: Option<DepthTarget>,
    /// The colors from before a group of shapes. It has the size of the color image.
    old_colors: Option<Image>,
    copied_pixels: u64,
    uploads: u64,
    write_backs: u64,
    color_upload: KeptUpload,
    depth_upload: KeptUpload,
    /// Each download waits for the GPU, so one buffer is sufficient.
    download: KeptDownload,
}

impl Targets {
    /// The GPU has the correct pixels for a draw, so `read` changes nothing.
    pub fn contain(&self, color: ColorBuffer, depth: Option<DepthBuffer>, part: Part) -> bool {
        self.contain_color(color, part) && depth.is_none_or(|depth| self.contain_depth(depth, part))
    }

    /// Reads the buffers that the GPU does not have, and writes the old ones back.
    pub fn read(
        &mut self,
        device: &Device,
        color: ColorBuffer,
        depth: Option<DepthBuffer>,
        part: Part,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        let shares_bytes = self.new_depths_share_bytes(depth, part);
        if !self.contain_color(color, part) || shares_bytes {
            if shares_bytes || !self.depths_can_stay(color, part) {
                self.write(&ALL, memory)?;
            } else if let Some(old) = self.color.take() {
                old.write(&mut self.download, memory)?;
                self.write_backs += 1;
            }
            self.old_colors = None;
            self.uploads += 1;
            self.color = Some(Target::read(
                device,
                &mut self.color_upload,
                color,
                part,
                memory,
            )?);
        }
        let (Some(color), Some(buffer)) = (&self.color, depth) else {
            return Ok(());
        };
        if !self.contain_depth(buffer, part) {
            if let Some(depth) = self.depth.take() {
                depth.write(&mut self.download, memory)?;
                self.write_backs += 1;
            }
            self.uploads += 1;
            let kept = &mut self.depth_upload;
            let depth = DepthTarget::read(device, kept, buffer, part, color.image(), memory)?;
            self.depth = Some(depth);
        }
        Ok(())
    }

    /// Tells if the colors have a common byte with a depth buffer that the next draw needs first, or
    /// with the depth buffer that it replaces. The memory must then have the colors before the
    /// depths.
    fn new_depths_share_bytes(&self, depth: Option<DepthBuffer>, part: Part) -> bool {
        let Some(color) = &self.color else {
            return false;
        };
        let Some(new) = depth.filter(|&depth| !self.contain_depth(depth, part)) else {
            return false;
        };
        let old = self.depth.as_ref().map(DepthTarget::addresses);
        let mut areas = old.into_iter().chain([depth_target::addresses(new, part)]);
        areas.any(|area| have_common_byte(&area, &color.addresses()))
    }

    /// Tells if the depths can stay on the GPU while the color buffer changes. The two images of a
    /// render pass must have the same size. Two buffers with a common byte go to the memory together.
    fn depths_can_stay(&self, new: ColorBuffer, part: Part) -> bool {
        let old = self.color.as_ref().map(Target::addresses);
        let mut colors = old.into_iter().chain([target::addresses(new, part)]);
        self.depth.as_ref().is_some_and(|depth| {
            let texture = depth.image().texture();
            (texture.width(), texture.height()) == (new.stride, part.lines)
                && !colors.any(|area| have_common_byte(&area, &depth.addresses()))
        })
    }

    fn contain_color(&self, buffer: ColorBuffer, part: Part) -> bool {
        let is_correct = |target: &Target| target.contains(buffer, part);
        self.color.as_ref().is_some_and(is_correct)
    }

    fn contain_depth(&self, buffer: DepthBuffer, part: Part) -> bool {
        let is_correct = |target: &DepthTarget| target.contains(buffer, part);
        self.depth.as_ref().is_some_and(is_correct)
    }

    /// Tells if a target has an address in this area.
    pub fn touch(&self, area: &Range<u64>) -> bool {
        let color = self.color.as_ref().map(Target::addresses);
        let depth = self.depth.as_ref().map(DepthTarget::addresses);
        color
            .into_iter()
            .chain(depth)
            .any(|target| have_common_byte(&target, area))
    }

    /// Writes the targets with an address in this area to the memory. If the two targets have a
    /// common byte, the depth comes last.
    pub fn write(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Error> {
        let color = &mut self.color;
        if let Some(color) = color.take_if(|color| have_common_byte(&color.addresses(), area)) {
            color.write(&mut self.download, memory)?;
            self.write_backs += 1;
        }
        let depth = &mut self.depth;
        if let Some(depth) = depth.take_if(|depth| have_common_byte(&depth.addresses(), area)) {
            depth.write(&mut self.download, memory)?;
            self.write_backs += 1;
        }
        Ok(())
    }

    /// Copies the colors of an area. The color buffer must be there.
    pub fn copy_colors(
        &mut self,
        device: &Device,
        command: &CommandBuffer,
        area: Area,
    ) -> Result<(), Error> {
        let Some(color) = &self.color else {
            return Ok(());
        };
        let source = color.image().texture();
        let copy = match self.old_colors.take() {
            Some(copy) => copy,
            None => Image::new(device, Kind::Color, source.width(), source.height())?,
        };
        let (x, y) = area.start;
        let (width, height) = (area.end.0 + 1 - x, area.end.1 + 1 - y);
        command.blit_texture(
            BlitInfo::default()
                .with_source_texture(source)
                .with_source_region(0, x, y, width, height)
                .with_destination_texture(copy.texture())
                .with_destination_region(0, x, y, width, height)
                .with_load_op(LoadOp::DONT_CARE)
                .with_filter(Filter::Nearest),
        );
        self.old_colors = Some(copy);
        self.copied_pixels += u64::from(width) * u64::from(height);
        Ok(())
    }

    pub fn copied_pixels(&self) -> u64 {
        self.copied_pixels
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

    /// Nothing if no draw needed them.
    pub fn old_colors(&self) -> Option<&Image> {
        self.old_colors.as_ref()
    }

    /// Runs `record` in a render pass that keeps the present pixels.
    pub fn render(
        &self,
        device: &Device,
        command: &CommandBuffer,
        has_depth: bool,
        record: impl FnOnce(&RenderPass),
    ) -> Result<(), Error> {
        let Some(color) = &self.color else {
            return Ok(());
        };
        let color = ColorTargetInfo::default()
            .with_texture(color.image().texture())
            .with_load_op(LoadOp::LOAD)
            .with_store_op(StoreOp::STORE);
        let depth = self.depth.as_ref().filter(|_| has_depth).map(|depth| {
            DepthStencilTargetInfo::new()
                .with_texture(depth.image().texture())
                .with_load_op(LoadOp::LOAD)
                .with_store_op(StoreOp::STORE)
        });
        let pass = device.begin_render_pass(command, &[color], depth.as_ref())?;
        record(&pass);
        device.end_render_pass(pass);
        Ok(())
    }
}
