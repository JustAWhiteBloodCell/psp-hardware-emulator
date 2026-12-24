//! The color buffer and the depth buffer that the GPU has now.

use super::{
    Error,
    depth_target::DepthTarget,
    target::{Part, Target},
};
use gpu::{Image, Kind};
use psp_core::{
    graphics_engine::state::{Area, ColorBuffer, DepthBuffer},
    memory::Memory,
};
use sdl3::gpu::{
    BlitInfo, ColorTargetInfo, CommandBuffer, DepthStencilTargetInfo, Device, Filter, LoadOp,
    RenderPass, StoreOp,
};

/// The memory does not have the new pixels. The two images have the same size.
#[derive(Default)]
pub struct Targets {
    color: Option<Target>,
    depth: Option<DepthTarget>,
    /// The colors from before a group of shapes. It has the size of the color image.
    old_colors: Option<Image>,
    copied_pixels: u64,
}

impl Targets {
    /// Keeps the present color buffer if it has the correct pixels.
    pub fn read(
        &mut self,
        device: &Device,
        buffer: ColorBuffer,
        part: Part,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        let is_correct = |target: &Target| target.contains(buffer, part);
        if !self.color.as_ref().is_some_and(is_correct) {
            self.write(memory)?;
            self.old_colors = None;
            self.color = Some(Target::read(device, buffer, part, memory)?);
        }
        Ok(())
    }

    /// Reads the depth of the same pixels. The color buffer must be there.
    pub fn read_depth(
        &mut self,
        device: &Device,
        buffer: DepthBuffer,
        part: Part,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        let is_correct = |target: &DepthTarget| target.contains(buffer, part);
        let Some(color) = &self.color else {
            return Ok(());
        };
        if !self.depth.as_ref().is_some_and(is_correct) {
            write_depth(&mut self.depth, memory)?;
            let depth = DepthTarget::read(device, buffer, part, color.image(), memory)?;
            self.depth = Some(depth);
        }
        Ok(())
    }

    /// Writes all pixels to the memory.
    pub fn write(&mut self, memory: &mut Memory) -> Result<(), Error> {
        if let Some(color) = self.color.take() {
            color.write(memory)?;
        }
        write_depth(&mut self.depth, memory)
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

fn write_depth(depth: &mut Option<DepthTarget>, memory: &mut Memory) -> Result<(), Error> {
    match depth.take() {
        Some(depth) => depth.write(memory),
        None => Ok(()),
    }
}
