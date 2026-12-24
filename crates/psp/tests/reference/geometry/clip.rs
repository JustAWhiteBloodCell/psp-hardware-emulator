//! See docs/hardware/graphics-engine.md#clipping

use super::{ClipVertex, to_screen, vector::mix};
use psp_core::graphics_engine::state::State;

/// The first value of Z / W outside the limits.
const DEPTH_LIMIT: f32 = 1.0 + 1.0 / 32768.0;

pub type Triangle = [ClipVertex; 3];

/// The triangles that the GE draws. The last vertex gives the color for flat shading.
pub fn clip(triangle: &Triangle, state: &State) -> Vec<Triangle> {
    let is_behind = triangle.iter().all(|vertex| vertex.position[3] < 0.0);
    if is_behind || !are_visible(triangle, state) {
        return Vec::new();
    }
    let mut triangles = divide(&cut(triangle));
    triangles.retain(|corners| corners.iter().all(|v| to_screen(v, state).is_some()));
    if !state.has_smooth_shading() {
        for vertex in triangles.iter_mut().flatten() {
            vertex.color = triangle[2].color;
        }
    }
    triangles
}

/// The GE draws a full rectangle or nothing.
pub fn is_rectangle_visible(corners: &[ClipVertex; 2], state: &State) -> bool {
    are_visible(corners, state)
}

fn are_visible(vertices: &[ClipVertex], state: &State) -> bool {
    let is_clamped = state.is_depth_clamped();
    let is_on_screen = |vertex: &ClipVertex| {
        let will_be_clipped = is_clamped && near_distance(vertex) <= 0.0;
        will_be_clipped || to_screen(vertex, state).is_some()
    };
    if !vertices.iter().all(is_on_screen) {
        return false;
    }
    let depths = || vertices.iter().map(|v| v.position[2] / v.position[3]);
    let near = depths().filter(|&depth| depth <= -DEPTH_LIMIT).count();
    let far = depths().filter(|&depth| depth >= DEPTH_LIMIT).count();
    if is_clamped {
        near < vertices.len() && far < vertices.len()
    } else {
        near + far == 0
    }
}

/// Below 0 if the vertex is before the plane Z = -W.
fn near_distance(vertex: &ClipVertex) -> f32 {
    vertex.position[2] + vertex.position[3]
}

/// The corners of the part that is not before the plane Z = -W.
fn cut(triangle: &Triangle) -> Vec<ClipVertex> {
    let mut corners = Vec::new();
    for (index, vertex) in triangle.iter().enumerate() {
        let next = &triangle[(index + 1) % 3];
        let (start, end) = (near_distance(vertex), near_distance(next));
        if start >= 0.0 {
            corners.push(*vertex);
        }
        if (start < 0.0) != (end < 0.0) {
            corners.push(between(vertex, next, start / (start - end)));
        }
    }
    corners
}

/// The part is 0 at the first vertex and 1 at the second one.
fn between(first: &ClipVertex, second: &ClipVertex, part: f32) -> ClipVertex {
    ClipVertex {
        position: mix(first.position, second.position, part),
        color: mix(first.color, second.color, part),
        second_color: mix(first.second_color, second.second_color, part),
        texture: mix(first.texture, second.texture, part),
        fog: mix([first.fog], [second.fog], part)[0],
    }
}

/// The triangles of a shape with 3 or 4 corners. All of them contain the first corner.
fn divide(corners: &[ClipVertex]) -> Vec<Triangle> {
    let Some((first, others)) = corners.split_first() else {
        return Vec::new();
    };
    let sides = others.windows(2);
    sides.map(|side| [*first, side[0], side[1]]).collect()
}
