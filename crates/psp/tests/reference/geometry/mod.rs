//! A small reference for the geometry of the graphics engine. It is only for tests.
//! It calculates vertices, and it does not draw pixels.
//! The formulas are in docs/hardware/graphics-engine.md#transformation

mod clip;
mod fog;
mod light;
mod screen;
mod texture;
mod vector;

pub use clip::{clip, is_rectangle_visible};
pub use fog::{add_fog, fog_level};
pub use screen::{ScreenVertex, is_in_depth_range, to_screen};

use psp_core::graphics_engine::state::State;

/// A vertex as the program gives it. If the vertex type has no color, the color has no effect.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub texture: [f32; 2],
    pub color: [u8; 4],
}

/// A vertex after the transformation. A color is 0 to 255.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClipVertex {
    /// X, Y, Z and W.
    pub position: [f32; 4],
    pub color: [f32; 4],
    /// The separate specular color.
    pub second_color: [f32; 3],
    /// S, T and Q. The coordinates of a pixel are S / Q and T / Q.
    pub texture: [f32; 3],
    /// 1 is no fog. It can be outside 0 to 1.
    pub fog: f32,
}

pub fn transform(vertex: &ModelVertex, state: &State) -> ClipVertex {
    let world = vector::move_point(&state.world_matrix(), vertex.position);
    let view = vector::move_point(&state.view_matrix(), world);
    let normal = vector::turn(&state.world_matrix(), model_normal(vertex, state));
    let surface = light::Surface {
        position: world,
        normal: vector::normalize_or_z(normal),
    };
    let (color, second_color) = if state.is_lighting_on() {
        light::light(&surface, vertex.color, state)
    } else {
        (light::unlit_color(vertex.color, state), [0.0; 3])
    };
    ClipVertex {
        position: vector::project(&state.projection_matrix(), view),
        color,
        second_color,
        texture: texture::coordinates(vertex, surface.normal, state),
        fog: fog::vertex_fog(view[2], state),
    }
}

fn model_normal(vertex: &ModelVertex, state: &State) -> [f32; 3] {
    if state.has_reversed_normals() {
        vertex.normal.map(|value| -value)
    } else {
        vertex.normal
    }
}
