//! See docs/hardware/graphics-engine.md#bones

use super::Vertex;
use psp_core::graphics_engine::state::State;

/// Gives the vertex in model coordinates. Without weights, it does not change.
pub fn apply(vertex: &Vertex, state: &State) -> Vertex {
    let _ = state;
    *vertex
}
