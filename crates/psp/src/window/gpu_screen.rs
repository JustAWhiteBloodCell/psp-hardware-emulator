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
            contents: Contents::new(&device)?,
            window: ClaimedWindow::new(&device, window)?,
        })
    }

    pub fn window(&self) -> &Window {
        self.window.window()
    }

    /// An error can come from a lost device. The run then ends, because each later picture could
    /// be wrong.
    pub fn show(&mut self, rgb: Option<&[u8]>, menu: &Menu) -> Result<(), Box<dyn Error>> {
        self.try_to_show(rgb, menu).map_err(|error| {
            format!("the GPU cannot show the picture, so the run ends: {error}").into()
        })
    }

    /// A minimized window shows nothing, and this is not an error.
    fn try_to_show(&mut self, rgb: Option<&[u8]>, menu: &Menu) -> Result<(), Box<dyn Error>> {
        self.contents.update(rgb, menu)?;
        let contents = &self.contents;
        self.window
            .show(|command, texture| contents.draw(command, texture))?;
        Ok(())
    }
}
