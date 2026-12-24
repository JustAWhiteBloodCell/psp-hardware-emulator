//! See docs/hardware/graphics-engine.md#transformation

use super::ClipVertex;
use psp_core::graphics_engine::state::State;

/// A position in the color buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenVertex {
    /// X and Y in pixels. They are multiples of 1/16.
    pub position: [f32; 2],
    /// A whole number from 0 to 65535.
    pub depth: f32,
    /// 1/W, for the perspective of the texture.
    pub inverse_w: f32,
}

/// Gives nothing if the position is outside the screen coordinates of the GE.
pub fn to_screen(vertex: &ClipVertex, state: &State) -> Option<ScreenVertex> {
    let _ = (vertex, state);
    None
}

/// The GE does not draw a pixel with a different depth.
pub fn is_in_depth_range(depth: f32, state: &State) -> bool {
    let _ = (depth, state);
    false
}
