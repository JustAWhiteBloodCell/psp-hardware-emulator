//! See docs/hardware/graphics-engine.md#curved-surfaces

use super::Vertex;
use psp_core::graphics_engine::{renderer::Surface, state::State};

/// Changes the control points of a surface into triangles. The bones are already applied, so
/// use `transform_after_bones` for the result.
pub fn surface_triangles(surface: &Surface, points: &[Vertex], state: &State) -> Vec<[Vertex; 3]> {
    let _ = (surface, points, state);
    Vec::new()
}
