//! The location of a texel. See docs/hardware/graphics-engine.md#texture-data.

const BLOCK_WIDTH: u32 = 16;
const BLOCK_LINES: u32 = 8;
const BLOCK_SIZE: u32 = BLOCK_WIDTH * BLOCK_LINES;

/// The numbers of the GE for a stride have 11 bits.
const STRIDE: u32 = 0x7FF;

pub struct Layout {
    /// The bits of one texel.
    bits: u32,
    line_size: u32,
    is_swizzled: bool,
}

impl Layout {
    /// The stride is in texels. A line has a multiple of 16 bytes.
    pub fn new(bits: u32, stride: u32, is_swizzled: bool) -> Self {
        let line_size = ((stride & STRIDE) * bits / 8) & !(BLOCK_WIDTH - 1);
        Self {
            bits,
            line_size: line_size.max(BLOCK_WIDTH),
            is_swizzled,
        }
    }

    pub fn offset(&self, x: u32, y: u32) -> usize {
        let byte = x * self.bits / 8;
        let offset = if self.is_swizzled {
            let block =
                y / BLOCK_LINES * self.line_size * BLOCK_LINES + byte / BLOCK_WIDTH * BLOCK_SIZE;
            block + y % BLOCK_LINES * BLOCK_WIDTH + byte % BLOCK_WIDTH
        } else {
            y * self.line_size + byte
        };
        offset as usize
    }

    /// The bytes to the end of the last texel, or of its block.
    pub fn size(&self, width: u32, height: u32) -> usize {
        let last = self.offset(width - 1, height - 1);
        if self.is_swizzled {
            (last + 1).next_multiple_of(BLOCK_SIZE as usize)
        } else {
            last + self.bits.div_ceil(8) as usize
        }
    }
}
