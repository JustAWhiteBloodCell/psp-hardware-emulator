//! The GPU draws the window, with the same device as the renderer.

use crate::{contents::Contents, graphics::Gpu, menu::Menu};
use gpu::ClaimedWindow;
use sdl3::video::Window;
use std::error::Error;

pub struct GpuScreen {
    contents: Contents,
    window: ClaimedWindow,
}

impl GpuScreen {
    pub fn new(gpu: &Gpu, window: Window) -> Result<Self, Box<dyn Error>> {
        let device = gpu.device()?;
        Ok(Self {
            contents: Contents::new(&device)?.with_screen(gpu.screen.clone()),
            window: ClaimedWindow::new(&device, window)?,
        })
    }

    pub fn window(&self) -> &Window {
        self.window.window()
    }

    /// An error can come from a lost device. The run then ends, because each later picture could
    /// be wrong.
    pub fn show(&mut self, rgb: Option<&[u8]>, menu: &Menu) -> Result<(), Box<dyn Error>> {
        let updated = self.contents.update(rgb, menu);
        describe(updated.and_then(|()| self.present()))
    }

    /// Shows the last picture of the screen image. See docs/design.md#screen-image
    pub fn show_screen(&mut self, menu: &Menu) -> Result<(), Box<dyn Error>> {
        let updated = self.contents.update_from_screen(menu);
        describe(updated.and_then(|()| self.present()))
    }

    /// A minimized window shows nothing, and this is not an error.
    fn present(&self) -> Result<(), Box<dyn Error>> {
        let contents = &self.contents;
        self.window
            .show(|command, texture| contents.draw(command, texture))?;
        Ok(())
    }
}

fn describe(result: Result<(), Box<dyn Error>>) -> Result<(), Box<dyn Error>> {
    result.map_err(|error| {
        format!("the GPU cannot show the picture, so the run ends: {error}").into()
    })
}
