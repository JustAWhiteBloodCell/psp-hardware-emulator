//! Calculations with vectors and matrices. A matrix has one column after the other.

pub fn dot<const N: usize>(a: [f32; N], b: [f32; N]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// The first three columns of the matrix.
pub fn turn(matrix: &[f32; 12], [x, y, z]: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|row| dot([x, y, z], [matrix[row], matrix[row + 3], matrix[row + 6]]))
}

/// All four columns of the matrix.
pub fn move_point(matrix: &[f32; 12], point: [f32; 3]) -> [f32; 3] {
    let turned = turn(matrix, point);
    std::array::from_fn(|row| turned[row] + matrix[row + 9])
}

pub fn project(matrix: &[f32; 16], [x, y, z]: [f32; 3]) -> [f32; 4] {
    std::array::from_fn(|row| {
        let columns = std::array::from_fn(|column| matrix[row + column * 4]);
        dot([x, y, z, 1.0], columns)
    })
}

/// The part is 0 for the first vector and 1 for the second one.
pub fn mix<const N: usize>(first: [f32; N], second: [f32; N], part: f32) -> [f32; N] {
    std::array::from_fn(|lane| first[lane] + (second[lane] - first[lane]) * part)
}

/// Gives the length 1 and the old length. A vector with the length 0 does not change.
pub fn normalize(vector: [f32; 3]) -> ([f32; 3], f32) {
    let length = dot(vector, vector).sqrt();
    if length == 0.0 {
        return (vector, 0.0);
    }
    (vector.map(|value| value / length), length)
}

/// A vector with the length 0 becomes Z.
pub fn normalize_or_z(vector: [f32; 3]) -> [f32; 3] {
    match normalize(vector) {
        (_, 0.0) => [0.0, 0.0, 1.0],
        (direction, _) => direction,
    }
}

pub fn add_scaled<const N: usize>(sum: [f32; N], vector: [f32; N], scale: f32) -> [f32; N] {
    std::array::from_fn(|lane| sum[lane] + vector[lane] * scale)
}

pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
