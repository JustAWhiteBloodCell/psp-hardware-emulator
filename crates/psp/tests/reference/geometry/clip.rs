//! See docs/hardware/graphics-engine.md#clipping

use super::{
    ClipVertex,
    number::{add, multiply, reciprocal, shorten},
    to_screen,
    vector::mix,
};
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

/// The GE draws a full rectangle or nothing. It does not clip a point or a rectangle, so all their
/// vertices must be on the screen.
pub fn is_rectangle_visible(corners: &[ClipVertex; 2], state: &State) -> bool {
    are_before_camera(corners) && are_on_screen(corners, state) && !is_outside_one_limit(corners)
}

pub fn is_point_visible(vertex: &ClipVertex, state: &State) -> bool {
    are_on_screen(&[*vertex], state) && !is_outside_one_limit(&[*vertex])
}

/// The part of the line that the GE draws. The last vertex gives the color for flat shading.
pub fn clip_line(line: &[ClipVertex; 2], state: &State) -> Option<[ClipVertex; 2]> {
    let is_clamped = state.is_depth_clamped();
    if !are_visible(line, state) || !is_clamped && !are_before_camera(line) {
        return None;
    }
    let [mut first, mut last] = *line;
    if is_clamped && near_distance(&first) < 0.0 {
        first = new_vertex(&line[1], &line[0]);
    } else if is_clamped && near_distance(&last) < 0.0 {
        last = new_vertex(&line[0], &line[1]);
    }
    if !state.has_smooth_shading() {
        for vertex in [&mut first, &mut last] {
            vertex.color = line[1].color;
            vertex.second_color = line[1].second_color;
        }
    }
    let line = [first, last];
    are_on_screen(&line, state).then_some(line)
}

fn are_on_screen(vertices: &[ClipVertex], state: &State) -> bool {
    vertices.iter().all(|v| to_screen(v, state).is_some())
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

/// The corners of the part that is not before the plane Z = -W. The first one is a vertex with the
/// removed part after it.
fn cut(triangle: &Triangle) -> Vec<ClipVertex> {
    let is_inside = |index: usize| near_distance(&triangle[index % 3]) >= 0.0;
    let first = (0..3).find(|&index| is_inside(index) && !is_inside(index + 1));
    let mut corners = Vec::new();
    for index in (0..3).map(|step| first.unwrap_or(0) + step) {
        let (vertex, next) = (&triangle[index % 3], &triangle[(index + 1) % 3]);
        match (is_inside(index), is_inside(index + 1)) {
            (true, true) => corners.push(*vertex),
            (true, false) => corners.extend([*vertex, new_vertex(vertex, next)]),
            (false, true) => corners.push(new_vertex(next, vertex)),
            (false, false) => {}
        }
    }
    corners
}

/// The vertex on the plane Z = -W. All numbers have the precision of the GE.
fn new_vertex(inside: &ClipVertex, outside: &ClipVertex) -> ClipVertex {
    let distance = |vertex: &ClipVertex| add(vertex.position[2], vertex.position[3]);
    let length = shorten(add(distance(inside), -distance(outside)));
    let part = multiply(distance(inside), reciprocal(length));
    let steps = (part * 256.0 + 0.5).floor();
    ClipVertex {
        position: std::array::from_fn(|axis| {
            let (start, end) = (inside.position[axis], outside.position[axis]);
            let difference = shorten(add(end, -start));
            shorten(add(multiply(part, difference), start))
        }),
        color: mix_steps(inside.color, outside.color, steps).map(f32::floor),
        second_color: mix_steps(inside.second_color, outside.second_color, steps).map(f32::floor),
        texture: mix(inside.texture, outside.texture, part),
        fog: mix_steps([inside.fog], [outside.fog], steps)[0],
    }
}

/// There are 256 steps from the first to the second one.
fn mix_steps<const N: usize>(first: [f32; N], second: [f32; N], steps: f32) -> [f32; N] {
    std::array::from_fn(|lane| (first[lane] * (256.0 - steps) + second[lane] * steps) / 256.0)
}

/// The triangles of a shape with 3 or 4 corners. All of them contain the first corner.
fn divide(corners: &[ClipVertex]) -> Vec<Triangle> {
    let Some((first, others)) = corners.split_first() else {
        return Vec::new();
    };
    let sides = others.windows(2);
    sides.map(|side| [*first, side[0], side[1]]).collect()
}
