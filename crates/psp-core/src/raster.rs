//! The pixel that the LCD controller sends now. See docs/hardware/display.md#raster.

use crate::saved_state::{Section, StateError, Value};

/// The parts of a line in pixels, or the parts of a picture in lines.
pub struct Period {
    pub picture: u32,
    pub front_porch: u32,
    pub sync: u32,
    pub back_porch: u32,
}

impl Period {
    fn total(&self) -> u64 {
        self.sync_end() + u64::from(self.back_porch)
    }

    fn sync_end(&self) -> u64 {
        u64::from(self.picture) + u64::from(self.front_porch) + u64::from(self.sync)
    }
}

/// Position 0 is the start of the picture.
#[derive(Default)]
pub struct Raster {
    pub x: u32,
    pub y: u32,
    /// All lines after the start of the machine. It starts again at 0 after 32 bits.
    pub lines: u32,
    /// The value of `lines` in the last line of the last vertical sync.
    pub lines_at_sync: u32,
}

impl Raster {
    /// The pixels until the position goes to a different line. A raster with no size does
    /// not move. If a program made the picture smaller than the position, it moves at once.
    pub fn pixels_to_next_line(&self, horizontal: &Period, vertical: &Period) -> Option<u64> {
        if horizontal.total() == 0 || vertical.total() == 0 {
            return None;
        }
        if u64::from(self.y) >= vertical.total() {
            return Some(0);
        }
        Some(horizontal.total().saturating_sub(u64::from(self.x)))
    }

    pub fn advance(&mut self, pixels: u64, horizontal: &Period, vertical: &Period) {
        if horizontal.total() == 0 || vertical.total() == 0 {
            return;
        }
        let x = u64::from(self.x) + pixels;
        self.x = (x % horizontal.total()) as u32;
        self.advance_lines(x / horizontal.total(), vertical);
    }

    fn advance_lines(&mut self, lines: u64, vertical: &Period) {
        let y = u64::from(self.y) + lines;
        self.lines = self.lines.wrapping_add(lines as u32);
        if let Some(after_sync) = y.checked_sub(vertical.sync_end()) {
            let after_last_sync = after_sync % vertical.total();
            if after_last_sync < lines {
                self.lines_at_sync = self.lines.wrapping_sub(after_last_sync as u32 + 1);
            }
        }
        self.y = (y % vertical.total()) as u32;
    }
}

impl Value for Raster {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            x,
            y,
            lines,
            lines_at_sync,
        } = self;
        section.value(x)?;
        section.value(y)?;
        section.value(lines)?;
        section.value(lines_at_sync)
    }
}
