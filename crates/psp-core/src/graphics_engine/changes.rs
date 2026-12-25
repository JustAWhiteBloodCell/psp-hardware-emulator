//! The memory that the renderer changed. See docs/hardware/graphics-engine.md#renderer.

use super::{
    state::{State, TextureLevel},
    texture_memory::in_second_range,
};
use std::ops::Range;

const DEPTH_SIZE: u64 = 2;

/// Each area has the first address and the address after the last byte.
#[derive(Default)]
pub struct Changes(Vec<Range<u64>>);

impl Changes {
    /// Adds the buffers that a draw with this state can change.
    pub fn add_draw(&mut self, state: &State) {
        let color = state.color_buffer();
        let color_size = color.format.size() as u64;
        self.add(buffer(state, color.address.0, color.stride, color_size));
        if can_change_depth(state) {
            let depth = state.depth_buffer();
            self.add(buffer(state, depth.address.0, depth.stride, DEPTH_SIZE));
        }
    }

    fn add(&mut self, area: Range<u64>) {
        if !self.0.contains(&area) {
            self.0.push(area);
        }
    }

    /// Tells if a draw with this state reads a texture from the changed areas.
    pub fn are_in_texture(&self, state: &State) -> bool {
        let Some(texture) = state.texture().filter(|_| state.clear().is_none()) else {
            return false;
        };
        (0..=texture.last_level as u8)
            .map(|index| level(&state.texture_level(index), texture.format))
            .any(|read| {
                self.overlap(&read)
                    || in_second_range(&read).is_some_and(|area| self.overlap(&area))
            })
    }

    /// Tells if a palette load of this size reads from the changed areas.
    pub fn are_in_palette(&self, state: &State, size: usize) -> bool {
        let start = u64::from(state.palette().address.0);
        size > 0 && self.overlap(&(start..start + size as u64))
    }

    fn overlap(&self, read: &Range<u64>) -> bool {
        let overlaps = |area: &Range<u64>| read.start < area.end && area.start < read.end;
        self.0.iter().any(overlaps)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns true if there were changes.
    pub fn take(&mut self) -> bool {
        !std::mem::take(&mut self.0).is_empty()
    }
}

fn can_change_depth(state: &State) -> bool {
    match state.clear() {
        Some(clear) => clear.depth,
        None => state.depth_test().is_some() && state.writes_depth(),
    }
}

/// The buffer from its start to the last pixel in the scissor area.
fn buffer(state: &State, address: u32, stride: u32, pixel_size: u64) -> Range<u64> {
    let (x, y) = state.scissor().end;
    let pixels = u64::from(y) * u64::from(stride) + u64::from(x) + 1;
    let start = u64::from(address);
    start..start + pixels * pixel_size
}

/// A swizzled or compressed level has blocks of 8 lines or less, so the height is a multiple of 8.
fn level(level: &TextureLevel, format: u32) -> Range<u64> {
    let bits = match format {
        4 | 8 => 4,
        5 | 9 | 10 => 8,
        0..=2 | 6 => 16,
        _ => 32,
    };
    let lines = u64::from(level.height).next_multiple_of(8);
    let pixels = u64::from(level.stride.max(level.width)) * lines;
    let start = u64::from(level.address.0);
    start..start + pixels * bits / 8
}
