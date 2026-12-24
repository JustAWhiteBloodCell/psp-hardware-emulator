//! The curve of a surface in one direction. See docs/hardware/graphics-engine.md#curved-surfaces

use psp_core::graphics_engine::renderer::SurfaceKind;

const OPEN_START: u32 = 1;
const OPEN_END: u32 = 2;
/// A Bezier curve is a spline with these knots.
const BEZIER_KNOTS: Knots = [0, 0, 0, 1, 1, 1];

/// The knots around a patch. The patch is between the third and the fourth one.
type Knots = [i32; 6];

/// The parts of a full patch.
const FULL: u32 = 256;

/// A location on the curve.
pub struct Sample {
    /// The first of the four control points.
    pub first: usize,
    /// The location between the two points of each step, in 1/256. The steps are in `mix_line`.
    pub parts: [i32; 6],
    /// The texture coordinate of a surface that has none.
    pub coordinate: f32,
}

/// The samples of each part that has its own triangles: a patch of a Bezier curve, or a full
/// spline.
pub fn curve(kind: SurfaceKind, points: u32, edges: u32, divisions: u32) -> Vec<Vec<Sample>> {
    let divisions = divisions.max(1);
    match kind {
        SurfaceKind::Bezier => {
            let patches = 0..(points - 1) / 3;
            patches.map(|patch| bezier(patch, divisions)).collect()
        }
        SurfaceKind::Spline { .. } => vec![spline(points - 3, edges, divisions)],
    }
}

fn bezier(patch: u32, divisions: u32) -> Vec<Sample> {
    let sample = |step| Sample {
        first: patch as usize * 3,
        ..sample(&BEZIER_KNOTS, patch, 0, location(step, divisions))
    };
    (0..=divisions).map(sample).collect()
}

fn spline(patches: u32, edges: u32, divisions: u32) -> Vec<Sample> {
    let sample = |step: u32| {
        // The last step is the end of the last patch.
        let patch = (step / divisions).min(patches - 1);
        let knots = spline_knots(patch, patches, edges);
        let at = location(step - patch * divisions, divisions);
        sample(&knots, patch, patch, at)
    };
    (0..=patches * divisions).map(sample).collect()
}

/// The location of a step in the patch, in 1/256. The two halves of a patch are symmetrical.
fn location(step: u32, divisions: u32) -> u32 {
    if step * 2 <= divisions {
        FULL * step / divisions
    } else {
        FULL - FULL * (divisions - step) / divisions
    }
}

/// The knots have a distance of 1. At an open edge, the knots after the edge move to it.
fn spline_knots(patch: u32, patches: u32, edges: u32) -> Knots {
    std::array::from_fn(|index| {
        let mut knot = patch as i32 + index as i32 - 2;
        if edges & OPEN_START != 0 {
            knot = knot.max(0);
        }
        if edges & OPEN_END != 0 {
            knot = knot.min(patches as i32);
        }
        knot
    })
}

/// `start` is the knot at the start of the patch.
fn sample(knots: &Knots, patch: u32, start: u32, at: u32) -> Sample {
    let position = (start * FULL + at) as i32;
    let part = |first: usize, last: usize| part(position, knots[first], knots[last]);
    Sample {
        first: patch as usize,
        parts: [
            part(0, 3),
            part(1, 4),
            part(2, 5),
            part(1, 3),
            part(2, 4),
            part(2, 3),
        ],
        coordinate: number(patch) + number(at) / number(FULL),
    }
}

/// The location between two knots, in 1/256 of their distance. The nearer knot gives the rounding.
fn part(position: i32, first: i32, last: i32) -> i32 {
    let full = FULL as i32;
    let (before, after) = (position - first * full, last * full - position);
    let distance = last - first;
    if before <= after {
        before / distance
    } else {
        full - after / distance
    }
}

/// The formula of de Boor for a degree of 3. The first result is the point on the curve, and the
/// second one is its direction: the difference of the two points of the last step.
pub fn mix_line<T: Copy, D>(
    points: [T; 4],
    parts: &[i32; 6],
    mix: impl Fn(T, T, i32) -> T,
    difference: impl Fn(T, T) -> D,
) -> (T, D) {
    let [a, b, c, d] = points;
    let first = [
        mix(a, b, parts[0]),
        mix(b, c, parts[1]),
        mix(c, d, parts[2]),
    ];
    let start = mix(first[0], first[1], parts[3]);
    let end = mix(first[1], first[2], parts[4]);
    (mix(start, end, parts[5]), difference(start, end))
}

/// The two numbers get 16 bits, and the larger one gives the size of the last bit. A part of 0 or
/// 256 gives a number without a change.
pub fn mix_number(first: f32, second: f32, part: i32) -> f32 {
    match part {
        0 => return first,
        256 => return second,
        _ => {}
    }
    let largest = first.abs().max(second.abs());
    if largest == 0.0 {
        return 0.0;
    }
    let exponent = (largest.to_bits() >> 23) as i32 - 127;
    let bit = 2.0_f64.powi(exponent - 15);
    let [first, second] = [first, second].map(|value| (f64::from(value) / bit).trunc());
    let result = first + ((second - first) * f64::from(part) / 256.0).floor();
    (result * bit) as f32
}

/// The largest number is 252 patches with 127 divisions.
fn number(value: u32) -> f32 {
    f32::from(value as u16)
}
