//! See docs/hardware/graphics-engine.md#clipping

use super::{ClipVertex, to_screen, vector::mix};
use psp_core::graphics_engine::state::State;

pub type Triangle = [ClipVertex; 3];

/// The triangles that the GE draws. The last vertex gives the color for flat shading.
pub fn clip(triangle: &Triangle, state: &State) -> Vec<Triangle> {
    let is_clamped = state.is_depth_clamped();
    let is_visible = if is_clamped {
        triangle.iter().any(|vertex| vertex.position[3] >= 0.0)
    } else {
        are_before_camera(triangle)
    };
    if !is_visible || !are_visible(triangle, state) {
        return Vec::new();
    }
    // Without the clamp, the GE does not clip.
    let mut triangles = if is_clamped {
        divide(&cut(triangle))
    } else {
        vec![*triangle]
    };
    triangles.retain(|corners| corners.iter().all(|v| to_screen(v, state).is_some()));
    if !state.has_smooth_shading() {
        for vertex in triangles.iter_mut().flatten() {
            vertex.color = triangle[2].color;
            vertex.second_color = triangle[2].second_color;
        }
    }
    triangles
}

/// The GE draws a full rectangle or nothing.
pub fn is_rectangle_visible(corners: &[ClipVertex; 2], state: &State) -> bool {
    are_before_camera(corners) && are_visible(corners, state)
}

fn are_before_camera(vertices: &[ClipVertex]) -> bool {
    vertices.iter().all(|vertex| vertex.position[3] > 0.0)
}

fn are_visible(vertices: &[ClipVertex], state: &State) -> bool {
    let is_clamped = state.is_depth_clamped();
    let is_on_screen = |vertex: &ClipVertex| {
        let will_be_clipped = is_clamped && near_distance(vertex) < 0.0;
        will_be_clipped || to_screen(vertex, state).is_some()
    };
    if !vertices.iter().all(is_on_screen) {
        return false;
    }
    !is_outside_one_limit(vertices)
}

/// A vertex at the limit is inside.
fn is_outside_one_limit(vertices: &[ClipVertex]) -> bool {
    (0..3).any(|axis| {
        [1.0, -1.0].into_iter().any(|sign| {
            let is_outside = |v: &ClipVertex| v.position[axis] * sign > v.position[3];
            vertices.iter().all(is_outside)
        })
    })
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
