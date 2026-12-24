//! See docs/hardware/graphics-engine.md#texture-coordinates

use super::{
    Vertex,
    light::{DIFFUSE_AND_SPECULAR, DIRECTIONAL, Surface, viewer},
    vector,
};
use psp_core::graphics_engine::state::{Light, State};

const MATRIX: u32 = 1;
pub const ENVIRONMENT: u32 = 2;

/// S, T and Q.
pub fn coordinates(vertex: &Vertex, surface: &Surface, state: &State) -> [f32; 3] {
    let mapping = state.texture_mapping();
    let [u, v] = vertex.texture;
    match mapping.mode {
        MATRIX => vector::move_point(&state.texture_matrix(), matrix_input(vertex, state)),
        ENVIRONMENT => {
            let coordinate = |light: u32| {
                let direction = light_direction(&state.light(light as u8), surface, state);
                f32::midpoint(vector::dot(direction, surface.normal), 1.0)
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

/// A direction with the length 0 does not change.
fn light_direction(light: &Light, surface: &Surface, state: &State) -> [f32; 3] {
    let start = if light.kind == DIRECTIONAL {
        [0.0; 3]
    } else {
        surface.position
    };
    let direction = vector::normalize(vector::add_scaled(light.position, start, -1.0)).0;
    if light.components == DIFFUSE_AND_SPECULAR {
        return vector::normalize(vector::add_scaled(direction, viewer(state), 1.0)).0;
    }
    direction
}

fn matrix_input(vertex: &Vertex, state: &State) -> [f32; 3] {
    let normal = super::model_normal(vertex, state);
    let [u, v] = vertex.texture;
    match state.texture_mapping().projection {
        0 => vertex.position,
        1 => [u, v, 0.0],
        2 => vector::normalize(normal).0,
        _ => normal,
    }
}
