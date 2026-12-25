//! The values of a pixel between the corners of a shape.
//! See docs/hardware/graphics-engine.md#smooth-colors

/// X and Y in 1/16 pixel.
pub type Place = [i64; 2];

const FRACTION_BITS: u32 = 14;
const RECIPROCAL_BITS: u32 = 16;

/// The change for 1/16 pixel, from the change for `size`.
fn step(change: i64, size: i64) -> i64 {
    let shift = size.ilog2() + RECIPROCAL_BITS;
    let reciprocal = (1_i128 << shift) / i128::from(size);
    let step = (i128::from(change) * reciprocal) >> (shift - FRACTION_BITS);
    step.try_into().unwrap()
}

fn cross(first: Place, second: Place) -> i64 {
    first[0] * second[1] - first[1] * second[0]
}

fn from(start: Place, end: Place) -> Place {
    [end[0] - start[0], end[1] - start[1]]
}

/// The result can be outside the limits of a color.
pub fn triangle_color(corners: &[(Place, u8); 3], pixel: Place) -> i64 {
    triangle_value(&corners.map(|(place, color)| (place, color.into())), pixel)
}

/// The triangle must have an area.
pub fn triangle_value(corners: &[(Place, i64); 3], pixel: Place) -> i64 {
    let [first, second, third] = corners.map(|(place, _)| place);
    let [value, second_value, third_value] = corners.map(|(_, value)| value);
    let (right, below) = (from(first, second), from(first, third));
    let changes = [second_value - value, third_value - value];
    let area = cross(right, below);
    let along = [
        cross([changes[0], right[1]], [changes[1], below[1]]),
        cross([right[0], changes[0]], [below[0], changes[1]]),
    ];
    let steps = along.map(|change| step(change * area.signum(), area.abs()));
    let (start, value) = start(corners);
    let sum = steps[0] * (pixel[0] - start[0]) + steps[1] * (pixel[1] - start[1]);
    value + (sum >> FRACTION_BITS)
}

/// The corner on the left, or the one on the right if the longest side in Y is on the right. A higher
/// corner is first.
fn start(corners: &[(Place, i64); 3]) -> (Place, i64) {
    let mut lines = *corners;
    lines.sort_by_key(|&([x, y], _)| (y, x));
    let [top, middle, bottom] = lines.map(|(place, _)| place);
    let has_flat_side = top[1] == middle[1] || middle[1] == bottom[1];
    let is_right = !has_flat_side && cross(from(top, bottom), from(top, middle)) > 0;
    let sign = if is_right { -1 } else { 1 };
    let start = corners.iter().min_by_key(|([x, y], _)| (x * sign, *y));
    *start.unwrap()
}

pub fn line_color(ends: [(Place, u8); 2], pixel: Place) -> i64 {
    line_value(ends.map(|(place, color)| (place, color.into())), pixel)
}

/// The line must have a length.
pub fn line_value([start, end]: [(Place, i64); 2], pixel: Place) -> i64 {
    let size = from(start.0, end.0);
    let axis = usize::from(size[0].abs() <= size[1].abs());
    let change = end.1 - start.1;
    let distance = (pixel[axis] - start.0[axis]) * size[axis].signum();
    let sum = step(change, size[axis].abs()) * distance;
    start.1 + (sum >> FRACTION_BITS)
}
