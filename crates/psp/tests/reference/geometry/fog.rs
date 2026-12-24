//! See docs/hardware/graphics-engine.md#fog

use psp_core::graphics_engine::state::State;

/// The value of a vertex. 1 is no fog.
pub fn vertex_fog(view_depth: f32, state: &State) -> f32 {
    state
        .fog()
        .map_or(1.0, |fog| (view_depth + fog.end) * fog.slope)
}

/// The level of a pixel. 255 is no fog.
pub fn fog_level(fog: f32) -> u8 {
    // This cast ignores the fraction, and it limits the result to 0 to 255.
    (fog * 256.0) as u8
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
