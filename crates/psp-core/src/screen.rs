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
    pub(crate) fn size(self) -> usize {
        match self {
            Self::Rgba8888 => 4,
            Self::Rgb565 | Self::Rgba5551 | Self::Rgba4444 => 2,
        }
    }

    fn rgb(self, pixel: &[u8]) -> [u8; 3] {
        let bits = |shift, count| {
            let value = u16::from_le_bytes([pixel[0], pixel[1]]) >> shift;
            widen(value & ((1_u16 << count) - 1), count)
        };
        match self {
            Self::Rgb565 => [bits(0, 5), bits(5, 6), bits(11, 5)],
            Self::Rgba5551 => [bits(0, 5), bits(5, 5), bits(10, 5)],
            Self::Rgba4444 => [bits(0, 4), bits(4, 4), bits(8, 4)],
            Self::Rgba8888 => [pixel[0], pixel[1], pixel[2]],
        }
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
        rgb.extend(
            line.chunks_exact(format.size())
                .flat_map(|pixel| format.rgb(pixel)),
        );
    }
    Some(rgb)
}
