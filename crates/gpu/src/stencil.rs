//! The reference value of the stencil test.

use crate::Error;
use sdl3::{
    gpu::{ColorTargetInfo, CommandBuffer, DepthStencilTargetInfo, Device, RenderPass},
    sys::gpu::SDL_SetGPUStencilReference,
};

/// A render pass that has not ended.
pub struct Pass<'a> {
    pass: &'a RenderPass,
}

impl Pass<'_> {
    /// The functions of `sdl3` use this pass.
    pub fn render_pass(&self) -> &RenderPass {
        self.pass
    }

    pub fn set_stencil_reference(&self, reference: u8) {
        // SAFETY: Only `render_pass` makes a `Pass`. It ends the render pass after the last use of
        // this reference, and the command buffer is borrowed until then.
        unsafe { SDL_SetGPUStencilReference(self.pass.raw(), reference) }
    }
}

/// Runs `draw` in a render pass, and then ends the pass.
///
/// The command buffer stays borrowed, so `draw` cannot submit it. Thus the pass is always active
/// when `draw` uses it.
pub fn render_pass<T>(
    device: &Device,
    command: &CommandBuffer,
    colors: &[ColorTargetInfo<'_>],
    depth_stencil: &DepthStencilTargetInfo<'_>,
    draw: impl FnOnce(&Pass<'_>) -> T,
) -> Result<T, Error> {
    let pass = device.begin_render_pass(command, colors, Some(depth_stencil))?;
    let result = draw(&Pass { pass: &pass });
    device.end_render_pass(pass);
    Ok(result)
}
