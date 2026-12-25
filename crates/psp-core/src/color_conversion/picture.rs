//! The picture of the video decoder. See docs/hardware/display.md#picture-buffers.

use crate::{address::PhysAddr, fault::Fault, memory::Memory};

const BLOCK: usize = 16;
/// One buffer has the left or the right half of these pixels.
const COLUMN_PAIR: usize = 2 * BLOCK;
/// Each buffer has each second line.
const LINES_IN_BUFFER: usize = BLOCK / 2;
const BRIGHTNESS_BUFFERS: usize = 4;

/// The size of the picture in blocks of 16 x 16 pixels.
#[derive(Clone, Copy)]
pub struct Size {
    width: usize,
    height: usize,
}

impl Size {
    /// Nothing if there is an unknown bit, or no pixel.
    pub fn parse(value: u32) -> Option<Self> {
        let field = |shift: u32| (value >> shift & 0x3F) as usize;
        let size = Self {
            width: field(8),
            height: field(16),
        };
        let is_known = value & !0x003F_3F00 == 0;
        (is_known && size.width != 0 && size.height != 0).then_some(size)
    }

    pub fn pixels_in_line(self) -> usize {
        self.width * BLOCK
    }

    /// The bytes of one column of a buffer for the brightness.
    fn column(self) -> usize {
        self.height * LINES_IN_BUFFER * BLOCK
    }

    /// The number of columns in a buffer of the left or the right half.
    fn columns(self, half: usize) -> usize {
        (self.width + 1 - half) / 2
    }
}

pub struct Format {
    pub pixel: Pixel,
    /// Pixels from one line to the next.
    pub stride: usize,
}

impl Format {
    pub fn parse(value: u32) -> Option<Self> {
        let pixel = match value & 0xFF {
            0b000 => Pixel::Rgba8888,
            0b010 => Pixel::Rgb565,
            0b100 => Pixel::Rgba5551,
            0b110 => Pixel::Rgba4444,
            _ => return None,
        };
        let stride = (value >> 8) as usize;
        Some(Self { pixel, stride })
    }
}

#[derive(Clone, Copy)]
pub enum Pixel {
    Rgba8888,
    Rgb565,
    Rgba5551,
    Rgba4444,
}

impl Pixel {
    pub fn size(self) -> usize {
        match self {
            Self::Rgba8888 => 4,
            Self::Rgb565 | Self::Rgba5551 | Self::Rgba4444 => 2,
        }
    }

    /// The transparency is always 0.
    fn append(self, color: [u8; 3], bytes: &mut Vec<u8>) {
        let [red, green, blue] = color.map(u16::from);
        let short = match self {
            Self::Rgba8888 => {
                bytes.extend(color);
                bytes.push(0);
                return;
            }
            Self::Rgb565 => blue >> 3 << 11 | green >> 2 << 5 | red >> 3,
            Self::Rgba5551 => blue >> 3 << 10 | green >> 3 << 5 | red >> 3,
            Self::Rgba4444 => blue >> 4 << 8 | green >> 4 << 4 | red >> 4,
        };
        bytes.extend(short.to_le_bytes());
    }
}

/// The numbers have 7 bits after the point.
pub struct Matrix {
    rows: [[i32; 3]; 3],
    black: i32,
}

impl Matrix {
    const POINT: u32 = 7;
    const MIDDLE_OF_COLOR: i32 = 128;

    pub fn parse(rows: [u32; 3], levels: u32) -> Option<Self> {
        const COLOR_HAS_SIGN: u32 = 1 << 8;
        let number = |row: u32, shift: u32| (row << (22 - shift)).cast_signed() >> 22;
        (levels & COLOR_HAS_SIGN != 0).then_some(Self {
            rows: rows.map(|row| [0, 10, 20].map(|shift| number(row, shift))),
            black: (levels & 0xFF).cast_signed(),
        })
    }

    fn color(&self, [brightness, cb, cr]: [u8; 3]) -> [u8; 3] {
        let inputs = [
            i32::from(brightness) - self.black,
            i32::from(cb) - Self::MIDDLE_OF_COLOR,
            i32::from(cr) - Self::MIDDLE_OF_COLOR,
        ];
        self.rows.map(|row| {
            let sum: i32 = row.iter().zip(inputs).map(|(a, b)| a * b).sum();
            let half = 1 << (Self::POINT - 1);
            ((sum + half) >> Self::POINT).clamp(0, 255) as u8
        })
    }
}

pub struct Picture<'a> {
    size: Size,
    buffers: [&'a [u8]; 8],
}

impl<'a> Picture<'a> {
    pub fn load(
        find: impl Fn(PhysAddr) -> Result<&'a Memory, Fault>,
        addresses: [PhysAddr; 8],
        size: Size,
    ) -> Result<Self, Fault> {
        let mut buffers = [&[][..]; 8];
        for (index, (buffer, address)) in buffers.iter_mut().zip(addresses).enumerate() {
            let columns = size.columns(index % 2);
            let column = if index < BRIGHTNESS_BUFFERS {
                size.column()
            } else {
                size.column() / 2
            };
            // A picture with one column has no right half.
            if columns != 0 {
                *buffer = find(address)?.slice(address, columns * column)?;
            }
        }
        Ok(Self { size, buffers })
    }

    /// All lines, with no space between them.
    pub fn convert(&self, matrix: &Matrix, pixel: Pixel) -> Vec<u8> {
        let (width, height) = (self.size.pixels_in_line(), self.size.height * BLOCK);
        let mut bytes = Vec::with_capacity(width * height * pixel.size());
        for y in 0..height {
            for x in 0..width {
                pixel.append(matrix.color(self.inputs(x, y)), &mut bytes);
            }
        }
        bytes
    }

    /// The brightness, Cb and Cr of a pixel.
    fn inputs(&self, x: usize, y: usize) -> [u8; 3] {
        let half = x / BLOCK % 2;
        let column = x / COLUMN_PAIR * self.size.column();
        let brightness = self.buffers[y % 2 * 2 + half];

        // Two pixels and two lines have one color.
        let color = self.buffers[BRIGHTNESS_BUFFERS + y / 2 % 2 * 2 + half];
        let pair = column / 2 + y / 4 * BLOCK + x % BLOCK / 2 * 2;
        [
            brightness[column + y / 2 * BLOCK + x % BLOCK],
            color[pair],
            color[pair + 1],
        ]
    }
}
