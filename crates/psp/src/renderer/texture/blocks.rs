//! Compressed textures. A block has 4 x 4 texels.
//! See docs/hardware/graphics-engine.md#compressed-textures.

use psp_core::{
    fault::Fault,
    graphics_engine::{state::TextureLevel, texture_memory},
    memory::Memory,
};

#[derive(Clone, Copy)]
pub enum BlockKind {
    Dxt1,
    Dxt3,
    Dxt5,
}

type Color = [u8; 4];

impl BlockKind {
    fn size(self) -> usize {
        match self {
            Self::Dxt1 => 8,
            Self::Dxt3 | Self::Dxt5 => 16,
        }
    }

    /// The colors are the first 8 bytes, and the alpha values come after them.
    fn texel(self, block: &[u8], x: u32, y: u32) -> Color {
        let color = color(block, x, y);
        let [red, green, blue, _] = color;
        let alpha = match self {
            Self::Dxt1 => return color,
            Self::Dxt3 => (bits(&block[8..16]) >> ((y * 4 + x) * 4) & 0xF) as u8 * 16,
            Self::Dxt5 => alpha(&block[8..16], y * 4 + x),
        };
        [red, green, blue, alpha]
    }
}

pub fn read(
    kind: BlockKind,
    level: &TextureLevel,
    (width, height): (u32, u32),
    memory: &Memory,
) -> Result<Vec<u8>, Fault> {
    let stride = match level.stride & 0x7FF {
        // A line of texels has 16 bytes or more.
        0 => 16 * 16 / kind.size() as u32,
        stride => stride,
    };
    let blocks_in_line = stride / 4;
    let number = |x: u32, y: u32| (y / 4 * blocks_in_line + x / 4) as usize;
    let size = (number(width - 1, height - 1) + 1) * kind.size();
    let bytes = texture_memory::read(memory, level.address, size)?;
    let texels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Ok(texels
        .flat_map(|(x, y)| {
            let block = &bytes[number(x, y) * kind.size()..][..kind.size()];
            kind.texel(block, x % 4, y % 4)
        })
        .collect())
}

/// Each line has one byte with four numbers of 2 bits. Then there are two colors of 16 bits.
fn color(block: &[u8], x: u32, y: u32) -> Color {
    let first = u16::from_le_bytes([block[4], block[5]]);
    let second = u16::from_le_bytes([block[6], block[7]]);
    let number = block[y as usize] >> (x * 2) & 3;
    let has_four_colors = first > second;
    let (first, second) = (rgb(first), rgb(second));
    match (number, has_four_colors) {
        (0, _) => first,
        (1, _) => second,
        (2, true) => mix(first, second, 2),
        (_, true) => mix(second, first, 2),
        (2, false) => mix(first, second, 1),
        (_, false) => [0; 4],
    }
}

/// Red is in the high bits. The low bits of a color stay 0.
fn rgb(color: u16) -> Color {
    [
        (color >> 8 & 0xF8) as u8,
        (color >> 3 & 0xFC) as u8,
        (color << 3 & 0xF8) as u8,
        255,
    ]
}

/// The first color has this weight, and the second one has the weight 1.
fn mix(first: Color, second: Color, weight: u16) -> Color {
    std::array::from_fn(|part| {
        let sum = u16::from(first[part]) * weight + u16::from(second[part]);
        (sum / (weight + 1)) as u8
    })
}

/// 16 numbers of 3 bits, and then two alpha values.
fn alpha(bytes: &[u8], texel: u32) -> u8 {
    let (first, second) = (bytes[6], bytes[7]);
    let number = (bits(bytes) >> (texel * 3) & 7) as u32;
    match number {
        0 => first,
        1 => second,
        _ if first > second => mix_alpha(first, second, number - 1, 7),
        6 => 0,
        7 => 255,
        _ => mix_alpha(first, second, number - 1, 5),
    }
}

/// The GE calculates with 8 bits after the point.
fn mix_alpha(first: u8, second: u8, step: u32, steps: u32) -> u8 {
    let part = |value: u8, weight: u32| u32::from(value) * (weight << 8) / steps;
    ((part(first, steps - step) + part(second, step) + 31) >> 8) as u8
}

fn bits(bytes: &[u8]) -> u64 {
    let value = |bits, &byte| bits << 8 | u64::from(byte);
    bytes.iter().rev().fold(0, value)
}
