//! The rules of a draw for each pixel, for the shader `rules.glsl`.

use super::switches;
use psp_core::{
    graphics_engine::state::{Blend, Comparison, State, Test},
    screen::PixelFormat,
};

/// Not a number of the GE. The new alpha is the alpha of the shape.
pub const SHAPE_ALPHA: u32 = 8;
/// This operation of the GE does not blend.
const NO_BLENDING: u32 = 6;
/// This logic operation keeps the new color.
const COPY: u32 = 3;

/// The block in the shader has the same sequence. A test is a comparison, a reference and a mask,
/// and the shader starts each test at a multiple of 16 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rules {
    bits: [i32; 4],
    kept: [i32; 4],
    alpha_test: [i32; 4],
    color_test: [i32; 4],
    stencil_test: [i32; 3],
    draws_stencil_failures: i32,
    fixed_source: [i32; 3],
    source_factor: i32,
    fixed_destination: [i32; 3],
    destination_factor: i32,
    fog_color: [i32; 3],
    has_fog: i32,
    blend_operation: i32,
    logic_operation: i32,
    stencil_operation: i32,
    lowest_depth: i32,
    highest_depth: i32,
    second_color_scale: i32,
    has_smooth_lines: i32,
    unused: i32,
    dither: [[i32; 4]; 4],
}

impl Rules {
    /// Clear mode has no tests, no blending and no logic operation.
    pub fn new(state: &State, draws_stencil_failures: bool, stencil_operation: u32) -> Self {
        let is_clear = state.clear().is_some();
        let used = |test: Option<Test>| test.filter(|_| !is_clear);
        let [comparison, reference, mask, _] = numbers(used(state.stencil_test()));
        let mut blend = state.blend().filter(|_| !is_clear).unwrap_or(Blend {
            source: 0,
            destination: 0,
            operation: NO_BLENDING,
            fixed_source: 0,
            fixed_destination: 0,
        });
        if switches::adds_to_old_color(state) {
            // The GPU adds the old color. The shader has no copy of it, and the value that it reads
            // is not defined. With this factor, that value has no effect.
            blend.fixed_destination = 0;
        }
        let (lowest_depth, highest_depth) = depth_range(state);
        let fog = state
            .fog()
            .filter(|_| !is_clear && !state.vertex_type().is_through);
        let logic = state.logic_operation().filter(|_| !is_clear);
        Self {
            bits: bits(state.color_buffer().format),
            kept: state.write_mask().to_le_bytes().map(i32::from),
            alpha_test: numbers(used(state.alpha_test())),
            color_test: numbers(used(state.color_test())),
            stencil_test: [comparison, reference, mask],
            draws_stencil_failures: draws_stencil_failures.into(),
            fixed_source: color(blend.fixed_source),
            source_factor: blend.source as i32,
            fixed_destination: color(blend.fixed_destination),
            destination_factor: blend.destination as i32,
            fog_color: color(fog.map_or(0, |fog| fog.color)),
            has_fog: fog.is_some().into(),
            blend_operation: blend.operation as i32,
            logic_operation: logic.unwrap_or(COPY) as i32,
            stencil_operation: stencil_operation as i32,
            lowest_depth: lowest_depth as i32,
            highest_depth: highest_depth as i32,
            second_color_scale: second_color_scale(state),
            has_smooth_lines: switches::has_smooth_lines(state).into(),
            unused: 0,
            // Clear mode also uses it.
            dither: state
                .dither()
                .unwrap_or_default()
                .map(|row| row.map(i32::from)),
        }
    }
}

/// The GE doubles the second color together with the texture. Clear mode does not add it.
fn second_color_scale(state: &State) -> i32 {
    let is_doubled = state.texture().is_some_and(|texture| texture.doubles_color);
    match (state.clear(), is_doubled) {
        (Some(_), _) => 0,
        (None, false) => 1,
        (None, true) => 2,
    }
}

/// The range has no effect in through mode.
fn depth_range(state: &State) -> (u32, u32) {
    if state.vertex_type().is_through {
        (0, 0xFFFF)
    } else {
        state.depth_range()
    }
}

/// Without a test, each pixel passes. The numbers of the comparisons are those of the GE.
fn numbers(test: Option<Test>) -> [i32; 4] {
    match test {
        None => [Comparison::Always as i32, 0, 0, 0],
        Some(test) => [
            test.comparison as i32,
            test.reference as i32,
            test.mask as i32,
            0,
        ],
    }
}

fn color(number: u32) -> [i32; 3] {
    let [red, green, blue, _] = number.to_le_bytes();
    [red, green, blue].map(i32::from)
}

fn bits(format: PixelFormat) -> [i32; 4] {
    match format {
        PixelFormat::Rgb565 => [5, 6, 5, 0],
        PixelFormat::Rgba5551 => [5, 5, 5, 1],
        PixelFormat::Rgba4444 => [4; 4],
        PixelFormat::Rgba8888 => [8; 4],
    }
}
