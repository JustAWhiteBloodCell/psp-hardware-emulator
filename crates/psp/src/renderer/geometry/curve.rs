//! The locations on a surface in one direction.
//! See docs/hardware/graphics-engine.md#curved-surfaces

use psp_core::graphics_engine::renderer::SurfaceKind;

/// The bits for the open edges of a spline.
const OPEN_START: u32 = 1;
const OPEN_END: u32 = 2;

/// The patch is between the third and the fourth knot.
type Knots = [f32; 6];

/// The structure in `surface.comp` has the same sequence.
#[derive(Clone, Copy)]
pub struct Sample {
    first_point: u32,
    /// The texture coordinate of a surface that has none.
    coordinate: f32,
    weights: [f32; 4],
    /// The weights for the direction of the curve.
    slopes: [f32; 4],
}

impl Sample {
    pub fn bytes(&self) -> impl Iterator<Item = u8> {
        let numbers = [self.coordinate].into_iter();
        let numbers = numbers.chain(self.weights).chain(self.slopes);
        let numbers = numbers.flat_map(f32::to_ne_bytes);
        self.first_point.to_ne_bytes().into_iter().chain(numbers)
    }
}

/// The locations in one direction. The surface has no triangles between two parts.
pub struct Curve {
    pub samples: Vec<Sample>,
    pub samples_in_part: u32,
}

/// The number of points is 4 or more. `edges` has the two bits of a spline.
pub fn curve(kind: SurfaceKind, points: u32, edges: u32, divisions: u32) -> Curve {
    let divisions = divisions.max(1);
    match kind {
        SurfaceKind::Bezier => {
            let patches = 0..(points - 1) / 3;
            Curve {
                samples: patches.flat_map(|patch| bezier(patch, divisions)).collect(),
                samples_in_part: divisions + 1,
            }
        }
        SurfaceKind::Spline { .. } => {
            let samples = spline(points - 3, edges, divisions);
            Curve {
                samples_in_part: samples.len() as u32,
                samples,
            }
        }
    }
}

fn bezier(patch: u32, divisions: u32) -> impl Iterator<Item = Sample> {
    (0..=divisions).map(move |step| {
        let part = to_float(step) / to_float(divisions);
        let (weights, slopes) = weights(&[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], part);
        Sample {
            first_point: patch * 3,
            coordinate: to_float(patch) + part,
            weights,
            slopes,
        }
    })
}

fn spline(patches: u32, edges: u32, divisions: u32) -> Vec<Sample> {
    let sample = |step: u32| {
        // The last location is the end of the last patch.
        let patch = (step / divisions).min(patches - 1);
        let coordinate = to_float(step) / to_float(divisions);
        let (weights, slopes) = weights(&knots(patch, patches, edges), coordinate);
        Sample {
            first_point: patch,
            coordinate,
            weights,
            slopes,
        }
    };
    (0..=patches * divisions).map(sample).collect()
}

/// The knots after an open edge move to it.
fn knots(patch: u32, patches: u32, edges: u32) -> Knots {
    let start = if edges & OPEN_START == 0 {
        f32::NEG_INFINITY
    } else {
        0.0
    };
    let end = if edges & OPEN_END == 0 {
        f32::INFINITY
    } else {
        to_float(patches)
    };
    let first = to_float(patch) - 2.0;
    [0.0, 1.0, 2.0, 3.0, 4.0, 5.0].map(|index| (first + index).clamp(start, end))
}

/// The four B-spline functions with a value in the patch. Each round makes the functions of the
/// next degree from those of the last one. The second result is the slope of each function.
fn weights(knots: &Knots, at: f32) -> ([f32; 4], [f32; 4]) {
    let mut weights = [1.0, 0.0, 0.0, 0.0];
    let mut slopes = [0.0; 4];
    for degree in 1..=3 {
        let mut next = [0.0; 4];
        slopes = [0.0; 4];
        for index in 0..degree {
            let (start, end) = (knots[3 - degree + index], knots[3 + index]);
            let part = weights[index] / (end - start);
            next[index] += (end - at) * part;
            next[index + 1] += (at - start) * part;
            slopes[index] -= 3.0 * part;
            slopes[index + 1] += 3.0 * part;
        }
        weights = next;
    }
    (weights, slopes)
}

/// The largest number is 252 patches with 127 divisions, so it has 16 bits.
fn to_float(number: u32) -> f32 {
    f32::from(number as u16)
}
