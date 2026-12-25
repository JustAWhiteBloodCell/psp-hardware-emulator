//! A small reference for the geometry of the graphics engine. It is only for tests.
//! It calculates vertices, and it does not draw pixels.
//! The formulas are in docs/hardware/graphics-engine.md#transformation
#![allow(
    dead_code,
    unused_imports,
    reason = "the renderer tests use only a part"
)]

mod bones;
mod clip;
mod coordinates;
mod curve;
mod fog;
mod light;
mod matrix;
mod number;
mod plane;
mod screen;
mod shape;
mod surface;
mod texture;
mod vector;

pub use clip::{clip, clip_line, is_point_visible, is_rectangle_visible};
pub use coordinates::{level_q, line_texel, rectangle_texel, triangle_texel};
pub use fog::{add_fog, fog_level};
pub use light::add_second_color;
pub use number::{add, multiply, reciprocal, shorten};
pub use plane::{Place, line_color, line_value, triangle_color, triangle_value};
pub use screen::{ScreenVertex, is_in_depth_range, to_screen};
pub use shape::{Flat, line, point, rectangle, triangle};
pub use surface::{surface_lines, surface_points, surface_triangles};
pub use texture::divide_by_q;

pub use psp_core::graphics_engine::renderer::{Effects, Vertex};
use psp_core::graphics_engine::state::State;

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
    /// The level of the fog. 255 is no fog.
    pub fog: f32,
}

pub fn transform(vertex: &Vertex, state: &State) -> ClipVertex {
    transform_after_bones(&bones::apply(vertex, state), state)
}

/// For the vertices of a surface. The bones changed its control points.
pub fn transform_after_bones(vertex: &Vertex, state: &State) -> ClipVertex {
    let world = vector::move_point(&state.world_matrix(), vertex.position);
    let normal = vector::turn(&state.world_matrix(), model_normal(vertex, state));
    let surface = light::Surface {
        position: world,
        normal: vector::normalize(normal).0,
    };
    let (color, second_color) = if state.is_lighting_on() {
        light::light(&surface, vertex.color, state)
    } else {
        (light::unlit_color(vertex.color, state), [0.0; 3])
    };
    ClipVertex {
        position: matrix::to_clip(vertex.position, state),
        color,
        second_color,
        texture: texture::coordinates(vertex, &surface, state),
        fog: fog::vertex_level(vertex.position, state).into(),
    }
}

fn model_normal(vertex: &Vertex, state: &State) -> [f32; 3] {
    if state.has_reversed_normals() {
        vertex.normal.map(|value| -value)
    } else {
        vertex.normal
    }
}
