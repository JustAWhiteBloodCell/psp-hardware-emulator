//! Divides the drawing area into parts that are as wide as the stride of the color buffer.
//!
//! A pixel after the stride is in the next line. See docs/hardware/graphics-engine.md#buffers

use psp_core::graphics_engine::state::Area;

/// Band 0 starts at the left side of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub number: u32,
    stride: u32,
}

impl Band {
    /// The GE draws a line of pixels after the line above it. Thus the last band comes first.
    pub fn all(area: Area, stride: u32) -> impl Iterator<Item = Self> {
        let numbers = (0..=area.end.0 / stride).rev();
        numbers.map(move |number| Self { number, stride })
    }

    /// How far a pixel moves to the left and down from the screen to the image.
    pub fn distance(self) -> [u32; 2] {
        [self.number * self.stride, self.number]
    }

    /// The part of the screen area in this band.
    pub fn part(self, area: Area) -> Option<Area> {
        let left = self.number * self.stride;
        let start = area.start.0.max(left);
        let end = area.end.0.min(left + self.stride - 1);
        (start <= end).then_some(Area {
            start: (start, area.start.1),
            end: (end, area.end.1),
        })
    }

    /// The place in the image of an area in this band.
    pub fn in_image(self, area: Area) -> Area {
        let place = |(x, y): (u32, u32)| (x - self.number * self.stride, y + self.number);
        Area {
            start: place(area.start),
            end: place(area.end),
        }
    }
}
