//! A small reference for the geometry of the graphics engine. It is only for tests.
//! It calculates vertices, and it does not draw pixels.
//! The formulas are in docs/hardware/graphics-engine.md#transformation

mod clip;
mod screen;
mod vector;

pub use clip::{clip, is_rectangle_visible};
pub use screen::{ScreenVertex, is_in_depth_range, to_screen};

use psp_core::graphics_engine::state::State;

/// A vertex as the program gives it. If the vertex type has no color, the color has no effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub texture: [f32; 2],
    pub color: [u8; 4],
}

/// A vertex after the transformation. A color is 0 to 255.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipVertex {
    /// X, Y, Z and W.
    pub position: [f32; 4],
    pub color: [f32; 4],
}

pub fn transform(vertex: &ModelVertex, state: &State) -> ClipVertex {
    let world = vector::move_point(&state.world_matrix(), vertex.position);
    let view = vector::move_point(&state.view_matrix(), world);
    ClipVertex {
        position: vector::project(&state.projection_matrix(), view),
        color: vertex.color.map(f32::from),
    }
}
