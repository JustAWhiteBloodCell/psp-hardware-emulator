use psp_core::screen::{HEIGHT, WIDTH};

pub const STRIDE: usize = 512;
const COLORS: [[u8; 4]; 8] = [
    [255, 255, 255, 255],
    [255, 255, 0, 255],
    [0, 255, 255, 255],
    [0, 255, 0, 255],
    [255, 0, 255, 255],
    [255, 0, 0, 255],
    [0, 0, 255, 255],
    [0, 0, 0, 255],
];

/// Eight vertical color bars as an RGBA8888 framebuffer.
pub fn color_bars() -> Vec<u8> {
    let color = |x: usize| COLORS[(x * COLORS.len() / WIDTH).min(COLORS.len() - 1)];
    let line: Vec<u8> = (0..STRIDE).flat_map(color).collect();
    line.repeat(HEIGHT)
}
