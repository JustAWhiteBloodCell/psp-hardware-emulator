//! See docs/hardware/graphics-engine.md#fog

use psp_core::graphics_engine::state::State;

/// The level of a pixel. 255 is no fog.
pub fn fog_level(fog: f32) -> u8 {
    let _ = fog;
    0
}

pub fn add_fog(color: [u8; 3], level: u8, state: &State) -> [u8; 3] {
    let _ = (level, state);
    color
}
