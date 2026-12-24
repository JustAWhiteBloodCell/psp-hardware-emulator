//! The curve of a surface in one direction. See docs/hardware/graphics-engine.md#curved-surfaces

use psp_core::graphics_engine::renderer::SurfaceKind;

const OPEN_START: u32 = 1;
const OPEN_END: u32 = 2;
/// A Bezier curve is a spline with these knots.
const BEZIER_KNOTS: Knots = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

/// The knots around a patch. The patch is between the third and the fourth one.
type Knots = [f32; 6];

/// A location on the curve.
pub struct Sample {
    /// The first of the four control points.
    pub first: usize,
    pub weights: [f32; 4],
    /// The weights for the direction of the curve.
    pub slopes: [f32; 4],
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
    let sample = |step| {
        let part = number(step) / number(divisions);
        Sample {
            first: patch as usize * 3,
            coordinate: number(patch) + part,
            ..sample(&BEZIER_KNOTS, part)
        }
    };
    (0..=divisions).map(sample).collect()
}

fn spline(patches: u32, edges: u32, divisions: u32) -> Vec<Sample> {
    let sample = |step: u32| {
        // The last step is the end of the last patch.
        let patch = (step / divisions).min(patches - 1);
        let coordinate = number(step) / number(divisions);
        Sample {
            first: patch as usize,
            coordinate,
            ..sample(&spline_knots(patch, patches, edges), coordinate)
        }
    };
    (0..=patches * divisions).map(sample).collect()
}

/// The knots have a distance of 1. At an open edge, the knots after the edge move to it.
fn spline_knots(patch: u32, patches: u32, edges: u32) -> Knots {
    std::array::from_fn(|index| {
        let mut knot = number(patch) + number(index as u32) - 2.0;
        if edges & OPEN_START != 0 {
            knot = knot.max(0.0);
        }
        if edges & OPEN_END != 0 {
            knot = knot.min(number(patches));
        }
        knot
    })
}

/// The formula of Cox and de Boor for a degree of 3.
fn sample(knots: &Knots, at: f32) -> Sample {
    let mut weights = [1.0, 0.0, 0.0, 0.0];
    let mut slopes = [0.0; 4];
    for degree in 1..=3 {
        let old = std::mem::take(&mut weights);
        for index in 0..degree {
            let (start, end) = (knots[3 - degree + index], knots[3 + index]);
            let part = old[index] / (end - start);
            weights[index] += (end - at) * part;
            weights[index + 1] += (at - start) * part;
            if degree == 3 {
                slopes[index] -= 3.0 * part;
                slopes[index + 1] += 3.0 * part;
            }
        }
    }
    Sample {
        first: 0,
        weights,
        slopes,
        coordinate: 0.0,
    }
}

/// The largest number is 252 patches with 127 divisions.
fn number(value: u32) -> f32 {
    f32::from(value as u16)
}
