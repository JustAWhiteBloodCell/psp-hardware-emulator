//! The texel of a pixel between the corners of a shape.
//! See docs/hardware/graphics-engine.md#texture-coordinates-of-a-pixel

use super::{
    Place,
    number::{exponent, reciprocal, shorten},
    plane::{level_pixel, line_value, triangle_value},
};

/// X and Y in 1/16 pixel, and S / W, T / W and Q / W.
type Corner = (Place, [f32; 3]);

/// The column and the line of the texel, for a texture with this width and height. They can be outside
/// the texture. If Q is 0 or less, there is no texel.
pub fn triangle_texel(corners: &[Corner; 3], pixel: Place, size: f64) -> Option<[i64; 2]> {
    texel(corners, size, |values| triangle_value(values, pixel))
}

pub fn line_texel(ends: &[Corner; 2], pixel: Place, size: f64) -> Option<[i64; 2]> {
    texel(ends, size, |values| line_value(*values, pixel))
}

/// S and Q change with X, and T changes with Y. If the texture is turned, S and T change places.
pub fn rectangle_texel(corners: &[Corner; 2], pixel: Place, size: f64) -> Option<[i64; 2]> {
    let [first, second] = corners.map(|(place, _)| place);
    let is_turned = (first[0] < second[0]) != (first[1] < second[1]);
    let corner = |place: Place| {
        let of = |axis: usize| corners[usize::from(place[axis] != first[axis])].1;
        let (s, t) = if is_turned { (1, 0) } else { (0, 1) };
        (place, [of(s)[0], of(t)[1], of(0)[2]])
    };
    let [left, top] = [0, 1].map(|axis| first[axis].min(second[axis]));
    let [right, bottom] = [0, 1].map(|axis| first[axis].max(second[axis]));
    let places = if first[0] < second[0] && is_turned {
        [first, second, [right, bottom]]
    } else {
        [[left, top], [right, top], [left, bottom]]
    };
    triangle_texel(&places.map(corner), pixel, size)
}

/// The Q that selects the level of a texture.
pub fn level_q(corners: &[Corner; 3], pixel: Place) -> f32 {
    let pixel = level_pixel(corners.map(|(place, _)| place), pixel);
    let [_, _, q] = coordinates(corners, |values| triangle_value(values, pixel));
    q
}

/// S, T and Q.
fn coordinates<const N: usize>(
    corners: &[Corner; N],
    value: impl Fn(&[(Place, i64); N]) -> i64,
) -> [f32; 3] {
    [0, 1, 2].map(|lane| {
        // The largest of the integers has 15 bits.
        let exponents = corners
            .iter()
            .filter_map(|(_, values)| exponent(values[lane]));
        let last_bit = 2.0_f64.powi(exponents.max().unwrap_or(0) - 14);
        let integer = |value: f32| (f64::from(value) / last_bit) as i64;
        let integers = corners.map(|(place, values)| (place, integer(values[lane])));
        let value = i32::try_from(value(&integers)).unwrap();
        shorten((f64::from(value) * last_bit) as f32)
    })
}

fn texel<const N: usize>(
    corners: &[Corner; N],
    size: f64,
    value: impl Fn(&[(Place, i64); N]) -> i64,
) -> Option<[i64; 2]> {
    let [s, t, q] = coordinates(corners, value);
    (q > 0.0).then(|| {
        [s, t].map(|coordinate| {
            let product = f64::from(coordinate) * f64::from(reciprocal(q));
            // An f64 has 52 bits after the first one, and the GE has 23.
            let coordinate = f64::from_bits(product.to_bits() >> 29 << 29);
            // This cast goes toward 0.
            (coordinate * size * 16.0) as i64 >> 4
        })
    })
}
