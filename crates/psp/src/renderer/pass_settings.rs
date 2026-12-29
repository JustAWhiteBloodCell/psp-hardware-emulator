//! Finds the settings of a render pass that the GPU does not have yet.
//! See docs/design.md#repeated-settings

use gpu::Image;
use sdl3::{gpu::GraphicsPipeline, sys::gpu::SDL_GPUGraphicsPipeline};
use std::ptr;

/// The settings end with the pass, so each pass needs a new one of these.
#[derive(Default)]
pub struct PassSettings<'a> {
    pipeline: Option<*mut SDL_GPUGraphicsPipeline>,
    images: Option<[&'a Image; 2]>,
    changes: u64,
}

impl<'a> PassSettings<'a> {
    pub fn changes_pipeline(&mut self, pipeline: &GraphicsPipeline) -> bool {
        let is_new = self.pipeline != Some(pipeline.raw());
        self.pipeline = Some(pipeline.raw());
        self.count(is_new)
    }

    pub fn changes_images(&mut self, images: [&'a Image; 2]) -> bool {
        let is_new = self
            .images
            .is_none_or(|old| !ptr::eq(old[0], images[0]) || !ptr::eq(old[1], images[1]));
        self.images = Some(images);
        self.count(is_new)
    }

    pub fn changes(&self) -> u64 {
        self.changes
    }

    fn count(&mut self, is_new: bool) -> bool {
        self.changes += u64::from(is_new);
        is_new
    }
}
