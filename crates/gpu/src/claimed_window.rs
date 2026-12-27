//! A window that shows images of the GPU. See docs/rust.md#unsafe-code

use crate::Error;
use sdl3::{
    gpu::{CommandBuffer, Device, PresentMode, SwapchainComposition, Texture},
    sys::gpu::SDL_ReleaseWindowFromGPUDevice,
    video::Window,
};

/// These modes do not wait for the display. The first one shows no parts of two pictures.
const FREE_MODES: [PresentMode; 2] = [PresentMode::Mailbox, PresentMode::Immediate];

/// The device has this window until the end of the value. It then releases the window, while the
/// window and the device still exist.
pub struct ClaimedWindow {
    window: Window,
    device: Device,
}

impl ClaimedWindow {
    /// It is an error if each picture must wait for the display.
    pub fn new(device: &Device, window: Window) -> Result<Self, Error> {
        let device = device.clone().with_window(&window)?;
        let claimed = Self { window, device };
        claimed.select_mode()?;
        Ok(claimed)
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    /// Shows the image that `record` draws into the texture. The texture has the size of the window
    /// in pixels, and its old pixels have no defined value. The result is `false` if the window
    /// can show no image now, for example because it is minimized.
    pub fn show(
        &self,
        record: impl FnOnce(&CommandBuffer, &Texture<'_>) -> Result<(), Error>,
    ) -> Result<bool, Error> {
        let command = self.device.acquire_command_buffer()?;
        let recorded = match command.acquire_swapchain_texture(&self.window) {
            Ok(Some(texture)) => record(&command, &texture),
            Ok(None) => {
                command.cancel();
                return Ok(false);
            }
            Err(error) => {
                command.cancel();
                return Err(error.into());
            }
        };
        // SDL does not permit a cancel of a command that has a texture of the window.
        command.submit()?;
        recorded.map(|()| true)
    }

    fn select_mode(&self) -> Result<(), Error> {
        let is_possible = |&mode: &PresentMode| {
            let colors = SwapchainComposition::Sdr;
            let result = self
                .device
                .set_swapchain_parameters(&self.window, mode, colors);
            result.is_ok()
        };
        let mode = FREE_MODES.iter().find(|mode| is_possible(mode));
        mode.map(|_| ()).ok_or(Error::OnlyWaits)
    }
}

impl Drop for ClaimedWindow {
    fn drop(&mut self) {
        // SAFETY: Only `new` makes this value, after the device claimed the window. The two fields
        // keep the device and the window alive until the end of this function, and SDL waits for
        // the GPU before it removes the images of the window. A `Window` cannot go to a
        // different thread, so this is the thread that made it.
        unsafe { SDL_ReleaseWindowFromGPUDevice(self.device.raw(), self.window.raw()) }
    }
}
