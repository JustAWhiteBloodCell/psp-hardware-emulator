//! The memory that the renderer has, because a draw uses it. See docs/hardware/graphics-engine.md#renderer.

use super::{
    state::{State, TextureLevel},
    texture_memory::in_second_range,
};
use crate::closed_memory::{contains, have_common_byte};
use std::ops::Range;

const DEPTH_SIZE: u64 = 2;
/// The address after the graphics memory. A draw after it is a fault.
const MEMORY_END: u64 = 0x0420_0000;

/// Each area has the first address and the address after the last byte. Two areas have no common
/// byte.
#[derive(Default)]
pub struct Changes(Vec<Range<u64>>);

impl Changes {
    /// Adds the buffers of a draw with this state. The renderer also keeps a depth buffer that the
    /// draw only reads, so a write by a different part must open its area.
    pub fn add_draw(&mut self, state: &State) {
        let color = state.color_buffer();
        let color_size = color.format.size() as u64;
        self.add(buffer(state, color.address.0, color.stride, color_size));
        if uses_depth(state) {
            let depth = state.depth_buffer();
            self.add(buffer(state, depth.address.0, depth.stride, DEPTH_SIZE));
        }
    }

    fn add(&mut self, area: Range<u64>) {
        if self.0.contains(&area) {
            return;
        }
        let mut all = area;
        while let Some(at) = self.0.iter().position(|old| have_common_byte(old, &all)) {
            let old = self.0.swap_remove(at);
            all = old.start.min(all.start)..old.end.max(all.end);
        }
        self.0.push(all);
    }

    pub fn areas(&self) -> &[Range<u64>] {
        &self.0
    }

    /// One area has all these addresses.
    pub fn contain(&self, addresses: &Range<u64>) -> bool {
        self.0.iter().any(|area| contains(area, addresses))
    }

    /// Removes one area that has a common byte with these addresses.
    pub fn take(&mut self, addresses: &Range<u64>) -> Option<Range<u64>> {
        let mut areas = self.0.iter();
        let at = areas.position(|area| have_common_byte(area, addresses))?;
        Some(self.0.swap_remove(at))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The addresses that a draw with this state reads as a texture.
pub fn texture_areas(state: &State) -> impl Iterator<Item = Range<u64>> {
    let texture = state.texture().filter(|_| state.clear().is_none());
    texture.into_iter().flat_map(move |texture| {
        (0..=texture.last_level as u8).flat_map(move |index| {
            let read = level(&state.texture_level(index), texture.format);
            let second = in_second_range(&read);
            [Some(read), second].into_iter().flatten()
        })
    })
}

fn uses_depth(state: &State) -> bool {
    match state.clear() {
        Some(clear) => clear.depth,
        None => state.depth_test().is_some(),
    }
}

/// The buffer from its start to the last pixel in the scissor area. A pixel after the stride is in a
/// later line. The renderer then has complete lines.
fn buffer(state: &State, address: u32, stride: u32, pixel_size: u64) -> Range<u64> {
    let (x, y) = state.scissor().end;
    let (x, y, stride) = (u64::from(x), u64::from(y), u64::from(stride));
    let pixels = match x.checked_div(stride) {
        None | Some(0) => y * stride + x + 1,
        Some(lines) => (y + lines + 1) * stride,
    };
    let start = u64::from(address);
    start..(start + pixels * pixel_size).min(MEMORY_END)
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
