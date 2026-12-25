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

/// The longest side in Y is on the right, and the GE goes from right to left.
fn starts_on_the_right(mut places: [Place; 3]) -> bool {
    places.sort_by_key(|&[x, y]| (y, x));
    let [top, middle, bottom] = places;
    let has_flat_side = top[1] == middle[1] || middle[1] == bottom[1];
    !has_flat_side && cross(from(top, bottom), from(top, middle)) > 0
}

/// The corner on the left or on the right. A higher corner is first.
fn start(corners: &[(Place, i64); 3]) -> (Place, i64) {
    let is_right = starts_on_the_right(corners.map(|(place, _)| place));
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

/// The center of a pixel. A center on the left or the top side is in the triangle.
fn is_inside(mut places: [Place; 3], center: Place) -> bool {
    let [first, second, third] = places;
    if cross(from(first, second), from(first, third)) < 0 {
        places.swap(1, 2);
    }
    (0..3).all(|at| {
        let side = from(places[at], places[(at + 1) % 3]);
        let distance = cross(side, from(places[at], center));
        let is_left_or_top = side[1] < 0 || side[1] == 0 && side[0] > 0;
        distance > 0 || distance == 0 && is_left_or_top
    })
}

/// The pixel that gives Q for the level of a texture. Four pixels of a line use the same one: the second
/// one in the direction of the GE. If it is outside the triangle, it is the first one that is inside.
/// See docs/hardware/graphics-engine.md#texture-levels
pub fn level_pixel(places: [Place; 3], [x, y]: Place) -> Place {
    let first = x.div_euclid(64) * 64 + 8;
    let mut four = [first, first + 16, first + 32, first + 48].map(|x| [x, y]);
    if starts_on_the_right(places) {
        four.reverse();
    }
    let mut candidates = [four[1]].into_iter().chain(four);
    candidates
        .find(|&center| is_inside(places, center))
        .unwrap()
}
