//! See docs/hardware/graphics-engine.md#transformation

use super::{
    ClipVertex,
    number::{add, multiply, reciprocal},
};
use psp_core::graphics_engine::state::State;

/// The first position after the screen coordinates.
const SCREEN_END: f32 = 4095.0 + 15.5 / 16.0;
const DEPTH_END: f32 = 65536.0;
const LAST_DEPTH: f32 = 65535.0;

/// A position in the color buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenVertex {
    /// X and Y in pixels. They are multiples of 1/16.
    pub position: [f32; 2],
    /// A whole number from 0 to 65535.
    pub depth: f32,
    /// 1/W, for the perspective of the texture.
    pub inverse_w: f32,
}

/// Gives nothing if the position is outside the screen coordinates of the GE.
pub fn to_screen(vertex: &ClipVertex, state: &State) -> Option<ScreenVertex> {
    if vertex.position[3] == 0.0 {
        return None;
    }
    let [x, y, mut depth] = screen_coordinates(vertex, state);
    if state.is_depth_clamped() {
        depth = depth.clamp(0.0, LAST_DEPTH);
    }
    let is_on_screen = |value| (0.0..SCREEN_END).contains(&value);
    if !is_on_screen(x) || !is_on_screen(y) || !(0.0..DEPTH_END).contains(&depth) {
        return None;
    }
    let (offset_x, offset_y) = state.screen_offset();
    Some(ScreenVertex {
        position: [to_sixteenths(x) - offset_x, to_sixteenths(y) - offset_y],
        depth: depth.floor(),
        inverse_w: reciprocal(vertex.position[3]),
    })
}

/// These coordinates do not have the screen offset.
fn screen_coordinates(vertex: &ClipVertex, state: &State) -> [f32; 3] {
    let viewport = state.viewport();
    let [x, y, z, w] = vertex.position;
    let position = [x, y, z];
    if position.iter().any(|value| !value.is_finite()) {
        return [f32::INFINITY; 3];
    }
    std::array::from_fn(|axis| {
        let part = multiply(position[axis], reciprocal(w));
        add(multiply(part, viewport.scale[axis]), viewport.center[axis])
    })
}

fn to_sixteenths(value: f32) -> f32 {
    (value * 16.0).floor() / 16.0
}

/// The GE does not draw a pixel with a different depth.
pub fn is_in_depth_range(depth: f32, state: &State) -> bool {
    let (minimum, maximum) = state.depth_range();
    (f32::from(minimum as u16)..=f32::from(maximum as u16)).contains(&depth)
}
