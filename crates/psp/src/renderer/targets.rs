//! The images of a render pass.

use super::{Error, kept_targets::KeptTargets};
use gpu::{Image, Kind};
use psp_core::graphics_engine::state::Area;
use sdl3::gpu::{
    BlitInfo, ColorTargetInfo, CommandBuffer, DepthStencilTargetInfo, Device, Filter, LoadOp,
    RenderPass, StoreOp,
};

#[derive(Default)]
pub struct Targets {
    pub kept: KeptTargets,
    /// The colors from before a group of shapes. It has the size of the last color image.
    old_colors: Option<Image>,
    copied_pixels: u64,
}

impl Targets {
    /// Copies the colors of an area. The color buffer must be there.
    pub fn copy_colors(
        &mut self,
        device: &Device,
        command: &CommandBuffer,
        area: Area,
    ) -> Result<(), Error> {
        let Some(color) = self.kept.color() else {
            return Err(Error::NoImage);
        };
        let source = color.texture();
        let has_same_size = |copy: &Image| {
            let copy = copy.texture();
            (copy.width(), copy.height()) == (source.width(), source.height())
        };
        let copy = match self.old_colors.take().filter(has_same_size) {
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
        let Some(color) = self.kept.color() else {
            return Err(Error::NoImage);
        };
        let color = ColorTargetInfo::default()
            .with_texture(color.texture())
            .with_load_op(LoadOp::LOAD)
            .with_store_op(StoreOp::STORE);
        let depth = self.kept.depth().filter(|_| has_depth).map(|depth| {
            DepthStencilTargetInfo::new()
                .with_texture(depth.texture())
                .with_load_op(LoadOp::LOAD)
                .with_store_op(StoreOp::STORE)
        });
        let pass = device.begin_render_pass(command, &[color], depth.as_ref())?;
        record(&pass);
        device.end_render_pass(pass);
        Ok(())
    }
}
