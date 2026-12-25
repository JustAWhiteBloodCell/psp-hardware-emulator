//! Counts the macroblocks of a picture, as the program of the Media Engine does.
//! See docs/hardware/video-decoder.md#emulation-with-a-decoder

use super::unsupported;
use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

/// The width and the height of a macroblock in pixels.
const PIXELS: usize = 16;
/// Bit 0 is for one field, bit 1 for the second field, and bit 2 for pairs of macroblocks.
const INTERLACED: u32 = 7;

#[derive(Default)]
pub struct Macroblocks {
    width: u8,
    height: u8,
    /// How many of them the program started.
    count: u32,
    has_error: bool,
}

impl Macroblocks {
    pub fn set_size(&mut self, value: u32) -> Result<(), Fault> {
        let [width, height, 0, 0] = value.to_le_bytes() else {
            return Err(unsupported("the size of a picture", value));
        };
        if width == 0 || height == 0 {
            return Err(unsupported("the size of a picture", value));
        }
        *self = Self {
            width,
            height,
            ..Self::default()
        };
        Ok(())
    }

    /// The program uses a different loop for an interlaced picture.
    pub fn set_layout(value: u32) -> Result<(), Fault> {
        if value & INTERLACED == 0 {
            Ok(())
        } else {
            Err(unsupported("an interlaced picture with the layout", value))
        }
    }

    pub fn size(&self) -> u32 {
        u32::from(self.height) << 8 | u32::from(self.width)
    }

    pub fn pixels(&self) -> (usize, usize) {
        (
            usize::from(self.width) * PIXELS,
            usize::from(self.height) * PIXELS,
        )
    }

    pub fn start_next(&mut self) -> Result<(), Fault> {
        if self.is_complete() {
            return Err(unsupported("a macroblock after the number", self.count));
        }
        self.count += 1;
        Ok(())
    }

    pub fn is_started(&self) -> bool {
        self.count != 0
    }

    pub fn is_complete(&self) -> bool {
        self.count == u32::from(self.width) * u32::from(self.height)
    }

    /// The line and the column of the last macroblock.
    pub fn position(&self) -> u32 {
        let last = self.count.saturating_sub(1);
        let width = u32::from(self.width).max(1);
        (last / width) << 8 | (last % width)
    }

    pub fn set_error(&mut self) {
        self.has_error = true;
    }

    pub fn has_error(&self) -> bool {
        self.has_error
    }
}

impl Value for Macroblocks {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            width,
            height,
            count,
            has_error,
        } = self;
        section.value(width)?;
        section.value(height)?;
        section.value(count)?;
        section.value(has_error)?;
        let total = u32::from(*width) * u32::from(*height);
        section.check(*count <= total, "the number of macroblocks")
    }
}
