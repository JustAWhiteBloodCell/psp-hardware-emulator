//! The GPU calls that the safe interface of `sdl3` does not have. See docs/rust.md#unsafe-code

mod buffer;
mod error;
mod image;
mod stencil;
mod transfer;

pub use buffer::vertex_buffer;
pub use error::Error;
pub use image::{Image, Kind, LARGEST_SIDE};
pub use stencil::{Pass, render_pass};
