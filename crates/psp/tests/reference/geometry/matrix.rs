//! Sums of products with the precision of the GE.
//! See docs/hardware/graphics-engine.md#precision-of-the-matrices

use super::number::{exponent, shorten};
use psp_core::graphics_engine::state::State;

type Matrix4 = [f32; 16];

/// X, Y, Z and W of a position in clip coordinates.
pub fn to_clip(position: [f32; 3], state: &State) -> [f32; 4] {
    let matrix = combine(&world_and_view(state), &state.projection_matrix());
    std::array::from_fn(|row| move_axis(&matrix, position, row))
}

/// Z of a position in view coordinates.
pub fn view_depth(position: [f32; 3], state: &State) -> f32 {
    move_axis(&world_and_view(state), position, 2)
}

/// S, T and Q of the input of the texture matrix.
pub fn to_texture(input: [f32; 3], state: &State) -> [f32; 3] {
    let matrix = extend(&state.texture_matrix());
    std::array::from_fn(|row| move_axis(&matrix, input, row))
}

fn world_and_view(state: &State) -> Matrix4 {
    combine(
        &extend(&state.world_matrix()),
        &extend(&state.view_matrix()),
    )
}

/// One number of the position after the matrix.
fn move_axis(matrix: &Matrix4, position: [f32; 3], row: usize) -> f32 {
    let [x, y, z] = position.map(shorten);
    sum([x, y, z, 1.0], std::array::from_fn(|k| matrix[k * 4 + row]))
}

/// Adds the row 0, 0, 0, 1.
fn extend(matrix: &[f32; 12]) -> Matrix4 {
    std::array::from_fn(|at| match (at / 4, at % 4) {
        (3, 3) => 1.0,
        (_, 3) => 0.0,
        (column, row) => matrix[column * 3 + row],
    })
}

/// The matrix that does the work of `first` and then of `second`.
fn combine(first: &Matrix4, second: &Matrix4) -> Matrix4 {
    std::array::from_fn(|at| {
        let (column, row) = (at / 4, at % 4);
        sum(
            std::array::from_fn(|k| first[column * 4 + k]),
            std::array::from_fn(|k| second[k * 4 + row]),
        )
    })
}

/// All terms lose the bits below the last bit of the largest term. Then the sum is exact.
fn sum(first: [f32; 4], second: [f32; 4]) -> f32 {
    let factors: Vec<(f32, f32)> = first.into_iter().zip(second).collect();
    let last_bits = factors.iter().filter_map(|&(a, b)| last_bit(a, b));
    let Some(largest) = last_bits.reduce(f64::max) else {
        return 0.0;
    };
    let terms = factors.iter().filter_map(|&(a, b)| {
        let product = f64::from(a) * f64::from(b);
        // The product loses its own small bits first.
        let bit = last_bit(a, b)?;
        Some(((product / bit).trunc() * bit / largest).trunc())
    });
    shorten((terms.sum::<f64>() * largest) as f32)
}

/// The value of the last bit of a product. A zero has none.
fn last_bit(first: f32, second: f32) -> Option<f64> {
    Some(2.0_f64.powi(exponent(first)? + exponent(second)? - 15))
}
