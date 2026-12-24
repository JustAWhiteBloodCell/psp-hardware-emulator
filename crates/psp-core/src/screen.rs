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

impl PixelFormat {
    /// The bytes of one pixel.
    pub fn size(self) -> usize {
        match self {
            Self::Rgba8888 => 4,
            Self::Rgb565 | Self::Rgba5551 | Self::Rgba4444 => 2,
        }
    }

    /// Red, green, blue and alpha. A format without alpha gives 255.
    pub fn rgba(self, pixel: &[u8]) -> [u8; 4] {
        let bits = |shift, count| {
            let value = u16::from_le_bytes([pixel[0], pixel[1]]) >> shift;
            widen(value & ((1_u16 << count) - 1), count)
        };
        match self {
            Self::Rgb565 => [bits(0, 5), bits(5, 6), bits(11, 5), 255],
            Self::Rgba5551 => [bits(0, 5), bits(5, 5), bits(10, 5), (pixel[1] >> 7) * 255],
            Self::Rgba4444 => [bits(0, 4), bits(4, 4), bits(8, 4), bits(12, 4)],
            Self::Rgba8888 => [pixel[0], pixel[1], pixel[2], pixel[3]],
        }
    }

    /// The pixel in the first `size` bytes. The low bits of each color get lost, so this is the
    /// opposite of `rgba`.
    pub fn encode(self, rgba: [u8; 4]) -> [u8; 4] {
        let counts = match self {
            Self::Rgb565 => [5, 6, 5, 0],
            Self::Rgba5551 => [5, 5, 5, 1],
            Self::Rgba4444 => [4; 4],
            Self::Rgba8888 => return rgba,
        };
        let mut pixel = 0;
        let mut shift = 0;
        for (color, count) in rgba.into_iter().zip(counts) {
            pixel |= (u32::from(color) >> (8 - count)) << shift;
            shift += count;
        }
        pixel.to_le_bytes()
    }
}

/// Repeat the high bits in the low bits, so that the maximum becomes 255.
fn widen(value: u16, count: u32) -> u8 {
    let high = value << (8 - count);
    (high | high >> count) as u8
}

/// Change a framebuffer into RGB bytes. `stride` is the line length in pixels.
/// Returns `None` if the framebuffer is too small.
pub fn to_rgb(framebuffer: &[u8], stride: usize, format: PixelFormat) -> Option<Vec<u8>> {
    let mut rgb = Vec::with_capacity(WIDTH * HEIGHT * 3);
    for y in 0..HEIGHT {
        let start = y * stride * format.size();
        let line = framebuffer.get(start..start + WIDTH * format.size())?;
        for pixel in line.chunks_exact(format.size()) {
            rgb.extend_from_slice(&format.rgba(pixel)[..3]);
        }
    }
    Some(rgb)
}
