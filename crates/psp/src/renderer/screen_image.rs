//! The picture on the GPU, for a window. See docs/design.md#screen-image

use super::Error;
use gpu::{Image, Kind};
use psp_core::screen::{HEIGHT, WIDTH};
use sdl3::gpu::{BlitInfo, CommandBuffer, Device, Filter, LoadOp};
use std::cell::RefCell;

const SIZE: (u32, u32) = (WIDTH as u32, HEIGHT as u32);

/// The renderers of a run share it, so it stays when the user loads a state.
#[derive(Default)]
pub struct ScreenImage(RefCell<Option<Image>>);

impl ScreenImage {
    /// The function gets the last picture. Its alpha has no meaning. Before the first picture, there
    /// is no image.
    pub fn look<T>(&self, look: impl FnOnce(&Image) -> T) -> Option<T> {
        self.0.borrow().as_ref().map(look)
    }

    /// Copies the picture at the start of a color buffer. The later draws do not change the copy.
    pub(super) fn copy(
        &self,
        device: &Device,
        command: &CommandBuffer,
        source: &Image,
    ) -> Result<(), Error> {
        let mut place = self.0.borrow_mut();
        let image = match place.take() {
            Some(image) => image,
            None => Image::new(device, Kind::Color, SIZE.0, SIZE.1)?,
        };
        command.blit_texture(
            BlitInfo::default()
                .with_source_texture(source.texture())
                .with_source_region(0, 0, 0, SIZE.0, SIZE.1)
                .with_destination_texture(image.texture())
                .with_destination_region(0, 0, 0, SIZE.0, SIZE.1)
                .with_load_op(LoadOp::DONT_CARE)
                .with_filter(Filter::Nearest),
        );
        *place = Some(image);
        Ok(())
    }
}
