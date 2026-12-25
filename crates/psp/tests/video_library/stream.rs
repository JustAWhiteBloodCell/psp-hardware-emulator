//! Makes a small video without an encoder. Its pixels are in the stream without compression.
//! See docs/design.md#video-library

/// The size in macroblocks of 16 x 16 pixels.
pub const COLUMNS: usize = 2;
pub const LINES: usize = 3;
const MACROBLOCKS: usize = COLUMNS * LINES;
const PIXELS: usize = 256;
const COLORS: usize = 64;

/// Writes bits, the high bit first.
#[derive(Default)]
struct Bits(Vec<bool>);

impl Bits {
    fn put(&mut self, count: u32, value: u32) {
        self.0
            .extend((0..count).rev().map(|bit| value >> bit & 1 == 1));
    }

    /// A number with a variable length: zeros, and then the same number of bits after a 1.
    fn number(&mut self, value: u32) {
        let length = (value + 1).ilog2();
        self.put(length, 0);
        self.put(length + 1, value + 1);
    }

    fn numbers(&mut self, values: &[u32]) {
        for &value in values {
            self.number(value);
        }
    }

    fn align(&mut self) {
        self.0.resize(self.0.len().next_multiple_of(8), false);
    }

    /// A 1 is after the last bit of each part.
    fn part(mut self, first: u8) -> Vec<u8> {
        self.put(1, 1);
        self.align();
        let byte = |bits: &[bool]| bits.iter().fold(0, |byte, &bit| byte << 1 | u8::from(bit));
        let mut part = vec![0, 0, 1, first];
        let mut zeros = 0;
        for byte in self.0.chunks(8).map(byte) {
            if zeros == 2 && byte <= 3 {
                part.push(3);
                zeros = 0;
            }
            part.push(byte);
            zeros = if byte == 0 { zeros + 1 } else { 0 };
        }
        part
    }
}

pub fn parameters() -> Vec<u8> {
    [video_parameters(), picture_parameters()].concat()
}

fn video_parameters() -> Vec<u8> {
    let mut bits = Bits::default();
    // The profile, its flags and the level.
    bits.put(24, 0x0042_C00A);
    // The number of this part, the size of the picture number, the display sequence (same as the
    // decode sequence), and one older picture.
    bits.numbers(&[0, 0, 2, 1]);
    bits.put(1, 0);
    bits.number(COLUMNS as u32 - 1);
    bits.number(LINES as u32 - 1);
    // Not interlaced, and no hidden part.
    bits.put(4, 0b1100);
    bits.part(0x67)
}

fn picture_parameters() -> Vec<u8> {
    let mut bits = Bits::default();
    bits.number(0);
    bits.number(0);
    // The simple entropy coding.
    bits.put(2, 0);
    bits.numbers(&[0, 0, 0]);
    // No weights, and the usual quantizers.
    bits.put(3, 0);
    bits.numbers(&[0, 0, 0]);
    // Each slice can turn the deblocking filter off.
    bits.put(3, 0b100);
    bits.part(0x68)
}

/// The start of the data of a slice, from macroblock 0.
fn slice(kind: u32, number: u32) -> Bits {
    let mut bits = Bits::default();
    bits.numbers(&[0, kind, 0]);
    bits.put(4, number);
    bits
}

/// Each byte of the picture comes from `value`, with the place of the byte in the stream.
pub fn key_picture(value: impl Fn(usize) -> u8) -> Vec<u8> {
    let mut bits = slice(7, 0);
    bits.number(0);
    bits.put(2, 0);
    // No change of the quantizer, and no filter.
    bits.numbers(&[0, 1]);
    for macroblock in 0..MACROBLOCKS {
        // The type for pixels without compression.
        bits.number(25);
        bits.align();
        let size = PIXELS + 2 * COLORS;
        for place in macroblock * size..(macroblock + 1) * size {
            bits.put(8, value(place).into());
        }
    }
    bits.part(0x65)
}

/// Each macroblock is equal to that of the last picture.
pub fn same_picture(number: u32) -> Vec<u8> {
    let mut bits = slice(5, number);
    bits.put(3, 0);
    bits.numbers(&[0, 1, MACROBLOCKS as u32]);
    bits.part(0x41)
}

/// The place in the stream of a pixel, or of a color value behind `skip` bytes.
pub fn place((x, y): (usize, usize), size: usize, skip: usize) -> usize {
    let macroblock = y / size * COLUMNS + x / size;
    macroblock * (PIXELS + 2 * COLORS) + skip + y % size * size + x % size
}
