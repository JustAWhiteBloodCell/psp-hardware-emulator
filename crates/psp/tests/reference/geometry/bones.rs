//! See docs/hardware/graphics-engine.md#bones

use super::{
    Vertex,
    number::{add, multiply, shorten},
};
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
        // The GE multiplies the matrix with the weight first.
        let bone = state
            .bone_matrix(index)
            .map(|value| multiply(weight, value));
        for row in 0..3 {
            position[row] = shorten(add(position[row], bone[9 + row]));
            position[row] = add_columns(position[row], &bone, row, vertex.position);
            normal[row] = add_columns(normal[row], &bone, row, vertex.normal);
        }
    }
    Vertex {
        position,
        normal,
        ..*vertex
    }
}

/// Adds the products with X, Y and Z, one after the other.
fn add_columns(start: f32, bone: &[f32; 12], row: usize, vector: [f32; 3]) -> f32 {
    let products = (0..3).map(|column| multiply(vector[column], bone[column * 3 + row]));
    products.fold(start, |sum, product| shorten(add(sum, product)))
}
