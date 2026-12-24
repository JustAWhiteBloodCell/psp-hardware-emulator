//! See docs/hardware/graphics-engine.md#bones

use super::{Vertex, vector};
use psp_core::graphics_engine::state::State;

/// Gives the vertex in model coordinates. Without weights, it does not change.
pub fn apply(vertex: &Vertex, state: &State) -> Vertex {
    let kind = state.vertex_type();
    if kind.weight == 0 {
        return *vertex;
    }
    let (mut position, mut normal) = ([0.0; 3], [0.0; 3]);
    let weights = vertex.weights.iter().take(kind.weight_count as usize);
    for (index, &weight) in weights.enumerate() {
        let bone = state.bone_matrix(index);
        let moved = vector::move_point(&bone, vertex.position);
        position = vector::add_scaled(position, moved, weight);
        normal = vector::add_scaled(normal, vector::turn(&bone, vertex.normal), weight);
    }
    Vertex {
        position,
        normal,
        ..*vertex
    }
}
