pub const WIDTH: usize = 480;
pub const HEIGHT: usize = 272;

/// The layout of one pixel. Red is in the lowest bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgb565,
    Rgba5551,
    Rgba4444,
    Rgba8888,
}

/// Change a framebuffer into RGB bytes. `stride` is the line length in pixels.
/// Returns `None` if the framebuffer is too small.
pub fn to_rgb(_framebuffer: &[u8], _stride: usize, _format: PixelFormat) -> Option<Vec<u8>> {
    None
}
