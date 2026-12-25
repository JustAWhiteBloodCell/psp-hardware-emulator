//! Shapes in screen coordinates. See docs/hardware/graphics-engine.md#shapes

use super::{
    ClipVertex, clip, clip_line, is_point_visible, is_rectangle_visible, number::multiply,
    to_screen, vector::mix,
};
use psp_core::graphics_engine::state::State;

/// One step of the screen coordinates.
const STEP: f32 = 1.0 / 16.0;

/// A vertex for through mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
    /// X, Y and the depth.
    pub position: [f32; 3],
    /// S / W, T / W and Q / W.
    pub texture: [f32; 3],
    pub color: [f32; 4],
    pub second_color: [f32; 3],
    pub fog: f32,
}

/// The vertex must be on the screen.
fn flat(vertex: &ClipVertex, state: &State) -> Flat {
    let screen = to_screen(vertex, state).unwrap();
    let [x, y] = screen.position;
    Flat {
        position: [x, y, screen.depth],
        texture: vertex
            .texture
            .map(|value| multiply(value, screen.inverse_w)),
        color: vertex.color,
        second_color: vertex.second_color,
        fog: vertex.fog,
    }
}

pub fn triangle(corners: &[ClipVertex; 3], state: &State) -> Vec<Flat> {
    let corners = clip(corners, state).into_iter().flatten();
    corners.map(|vertex| flat(&vertex, state)).collect()
}

pub fn point(vertex: &ClipVertex, state: &State) -> Vec<Flat> {
    let vertex = is_point_visible(vertex, state).then(|| flat(vertex, state));
    vertex.into_iter().collect()
}

pub fn line(ends: &[ClipVertex; 2], state: &State) -> Vec<Flat> {
    let ends = clip_line(ends, state).into_iter().flatten();
    ends.map(|vertex| flat(&vertex, state)).collect()
}

/// The two corners of each rectangle. With fog, there is one for each half.
pub fn rectangle(corners: &[ClipVertex; 2], state: &State) -> Vec<Flat> {
    if !is_rectangle_visible(corners, state) {
        return Vec::new();
    }
    let [first, second] = corners.each_ref().map(|corner| flat(corner, state));
    let ([x0, y0, _], [x1, y1, _]) = (first.position, second.position);
    // A center that is one step to the left of the shape is in it.
    let (mut start, mut end) = ([x0, y0], [x1, y1]);
    if x0 <= x1 {
        start[0] -= STEP;
    } else {
        end[0] -= STEP;
    }
    // This rectangle is turned, so the rule is also for its top side.
    if x0 < x1 && y0 > y1 {
        end[1] -= STEP;
    }
    let corner = |at: [f32; 2], fog: f32| Flat {
        position: [at[0], at[1], second.position[2]],
        texture: texture(&first, &second, at),
        fog,
        ..second
    };
    if state.fog().is_none() {
        return vec![corner(start, second.fog), corner(end, second.fog)];
    }
    let middle = x0 + ((x1 - x0) / 2.0 / STEP).trunc() * STEP;
    vec![
        corner(start, second.fog),
        corner([middle, end[1]], second.fog),
        corner([middle, start[1]], first.fog),
        corner(end, first.fog),
    ]
}

/// S and T change with X and Y. If the texture is turned, they change with Y and X.
fn texture(first: &Flat, second: &Flat, at: [f32; 2]) -> [f32; 3] {
    let part = |axis: usize| {
        let start = first.position[axis];
        let part = (at[axis] - start) / (second.position[axis] - start);
        // A shape without a size has the value of its first corner.
        if part.is_finite() { part } else { 0.0 }
    };
    let goes = |axis: usize| first.position[axis] < second.position[axis];
    let (s, t) = if goes(0) == goes(1) { (0, 1) } else { (1, 0) };
    let value = |lane: usize, axis: usize| {
        mix([first.texture[lane]], [second.texture[lane]], part(axis))[0]
    };
    [value(0, s), value(1, t), value(2, 0)]
}
