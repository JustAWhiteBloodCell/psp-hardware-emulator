//! The options for the window. See docs/design.md#window

use crate::{graphics::Gpu, host::Host, window::Window};
use std::error::Error;

#[derive(Clone, Copy, Default)]
pub struct Options {
    pub is_open: bool,
    /// The GPU is the default, so this changes nothing. Commands from before that can have it.
    pub names_gpu: bool,
    pub names_sdl: bool,
}

impl Options {
    pub fn examine(self) -> Result<(), Box<dyn Error>> {
        if self.names_gpu && self.names_sdl {
            return Err("use only one of --gpu-window and --sdl-window".into());
        }
        for (is_used, option) in [
            (self.names_gpu, "--gpu-window"),
            (self.names_sdl, "--sdl-window"),
        ] {
            if is_used && !self.is_open {
                return Err(format!("{option} needs --window").into());
            }
        }
        Ok(())
    }

    pub fn open_host(self, gpu: &Gpu) -> Result<Host, Box<dyn Error>> {
        if !self.is_open {
            return Host::without_window();
        }
        Ok(Host::with_window(if self.names_sdl {
            Window::open()?
        } else {
            Window::open_on(gpu)?
        }))
    }
}
