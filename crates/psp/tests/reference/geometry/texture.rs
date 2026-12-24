//! See docs/hardware/graphics-engine.md#texture-coordinates

use super::{ModelVertex, vector};
use psp_core::graphics_engine::state::State;

const MATRIX: u32 = 1;
const ENVIRONMENT: u32 = 2;

/// S, T and Q. The normal is in world coordinates.
pub fn coordinates(vertex: &ModelVertex, world_normal: [f32; 3], state: &State) -> [f32; 3] {
    let mapping = state.texture_mapping();
    let [u, v] = vertex.texture;
    match mapping.mode {
        MATRIX => vector::move_point(&state.texture_matrix(), matrix_input(vertex, state)),
        ENVIRONMENT => {
            let coordinate = |light: u32| {
                let position = state.light(light as u8).position;
                let direction = vector::normalize_or_z(position);
                f32::midpoint(vector::dot(direction, world_normal), 1.0)
            };
            [
                coordinate(mapping.lights.0),
                coordinate(mapping.lights.1),
                1.0,
            ]
        }
        _ => {
            let (scale, offset) = (mapping.scale, mapping.offset);
            [u * scale.0 + offset.0, v * scale.1 + offset.1, 1.0]
        }
    }
}

fn matrix_input(vertex: &ModelVertex, state: &State) -> [f32; 3] {
    let normal = super::model_normal(vertex, state);
    let [u, v] = vertex.texture;
    match state.texture_mapping().projection {
        0 => vertex.position,
        1 => [u, v, 0.0],
        2 => vector::normalize(normal).0,
        _ => normal,
    }
}
