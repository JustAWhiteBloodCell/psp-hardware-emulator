//! The color buffer and the depth buffer that the GPU has now.

use super::{
    Error,
    depth_target::DepthTarget,
    target::{Part, Target},
};
use psp_core::{
    graphics_engine::state::{ColorBuffer, DepthBuffer},
    memory::Memory,
};
use sdl3::gpu::{
    ColorTargetInfo, CommandBuffer, DepthStencilTargetInfo, Device, LoadOp, RenderPass, StoreOp,
};

/// The memory does not have the new pixels. The two images have the same size.
#[derive(Default)]
pub struct Targets {
    color: Option<Target>,
    depth: Option<DepthTarget>,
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

    /// Runs `record` in a render pass that keeps the present pixels.
    pub fn render(
        &self,
        device: &Device,
        has_depth: bool,
        record: impl FnOnce(&CommandBuffer, &RenderPass),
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
        let command = device.acquire_command_buffer()?;
        match device.begin_render_pass(&command, &[color], depth.as_ref()) {
            Ok(pass) => {
                record(&command, &pass);
                device.end_render_pass(pass);
                Ok(command.submit()?)
            }
            Err(error) => {
                command.cancel();
                Err(error.into())
            }
        }
    }
}

fn write_depth(depth: &mut Option<DepthTarget>, memory: &mut Memory) -> Result<(), Error> {
    match depth.take() {
        Some(depth) => depth.write(memory),
        None => Ok(()),
    }
}
