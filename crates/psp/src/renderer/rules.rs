//! The pixel tests of a draw, for the shader `pixel_tests.glsl`.

use psp_core::{
    graphics_engine::state::{Comparison, State, Test},
    screen::PixelFormat,
};

/// Not a number of the GE. The new alpha is the alpha of the shape.
pub const SHAPE_ALPHA: u32 = 8;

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
    stencil_operation: i32,
}

impl Rules {
    /// Clear mode has no tests.
    pub fn new(state: &State, draws_stencil_failures: bool, stencil_operation: u32) -> Self {
        let used = |test: Option<Test>| test.filter(|_| state.clear().is_none());
        let [comparison, reference, mask, _] = numbers(used(state.stencil_test()));
        Self {
            bits: bits(state.color_buffer().format),
            kept: state.write_mask().to_le_bytes().map(i32::from),
            alpha_test: numbers(used(state.alpha_test())),
            color_test: numbers(used(state.color_test())),
            stencil_test: [comparison, reference, mask],
            draws_stencil_failures: draws_stencil_failures.into(),
            stencil_operation: stencil_operation as i32,
        }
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

fn bits(format: PixelFormat) -> [i32; 4] {
    match format {
        PixelFormat::Rgb565 => [5, 6, 5, 0],
        PixelFormat::Rgba5551 => [5, 5, 5, 1],
        PixelFormat::Rgba4444 => [4; 4],
        PixelFormat::Rgba8888 => [8; 4],
    }
}
