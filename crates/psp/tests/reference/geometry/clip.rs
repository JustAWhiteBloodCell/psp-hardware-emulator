//! See docs/hardware/graphics-engine.md#clipping

use super::ClipVertex;
use psp_core::graphics_engine::state::State;

pub type Triangle = [ClipVertex; 3];

/// The triangles that the GE draws. The last vertex gives the color for flat shading.
pub fn clip(triangle: &Triangle, state: &State) -> Vec<Triangle> {
    let _ = (triangle, state);
    Vec::new()
}

/// The GE draws a full rectangle or nothing.
pub fn is_rectangle_visible(corners: &[ClipVertex; 2], state: &State) -> bool {
    let _ = (corners, state);
    false
}
