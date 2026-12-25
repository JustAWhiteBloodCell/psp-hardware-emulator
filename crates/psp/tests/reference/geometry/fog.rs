//! See docs/hardware/graphics-engine.md#fog

use super::{
    matrix,
    number::{add, multiply},
};
use psp_core::graphics_engine::state::State;

/// Without fog, a color keeps its value.
const NO_FOG: u8 = 255;

/// The level of a vertex in model coordinates.
pub fn vertex_level(position: [f32; 3], state: &State) -> u8 {
    state.fog().map_or(NO_FOG, |fog| {
        let depth = matrix::view_depth(position, state);
        fog_level(multiply(add(depth, fog.end), fog.slope))
    })
}

/// The first 8 bits after the point. A value that is not a number has the level of its sign.
pub fn fog_level(value: f32) -> u8 {
    if value.is_sign_negative() {
        0
    } else if value < 1.0 {
        (value * 256.0) as u8
    } else {
        255
    }
}

pub fn add_fog(color: [u8; 3], level: u8, state: &State) -> [u8; 3] {
    let Some(fog) = state.fog() else {
        return color;
    };
    let [red, green, blue, _] = fog.color.to_le_bytes();
    let fog_color = [red, green, blue];
    let level = u32::from(level);
    std::array::from_fn(|part| {
        let sum = u32::from(color[part]) * level + u32::from(fog_color[part]) * (255 - level);
        sum.div_ceil(256) as u8
    })
}
