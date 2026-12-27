//! The locations on a surface in one direction.
//! See docs/hardware/graphics-engine.md#curved-surfaces

use super::bytes::add_words;
use psp_core::graphics_engine::renderer::SurfaceKind;

/// The bits for the open edges of a spline.
const OPEN_START: u32 = 1;
const OPEN_END: u32 = 2;

/// The patch is between the third and the fourth knot.
type Knots = [i32; 6];

/// The parts of a full patch.
const FULL: i32 = 256;

/// The structure in `surface.comp` has the same sequence.
#[derive(Clone, Copy)]
pub struct Sample {
    first_point: u32,
    /// The texture coordinate of a surface that has none.
    coordinate: f32,
    /// The location between the two points of each step, in 1/256.
    parts: [i32; 6],
}

impl Sample {
    pub fn write(&self, bytes: &mut Vec<u8>) {
        add_words(bytes, [self.first_point, self.coordinate.to_bits()]);
        add_words(bytes, self.parts.map(i32::cast_unsigned));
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

/// All patches have the same knots, so a Bezier patch is a spline with one patch.
fn bezier(patch: u32, divisions: u32) -> impl Iterator<Item = Sample> {
    (0..=divisions).map(move |step| {
        let location = location(step, divisions);
        Sample {
            first_point: patch * 3,
            coordinate: coordinate(patch, location),
            parts: parts(&[0, 0, 0, 1, 1, 1], location),
        }
    })
}

fn spline(patches: u32, edges: u32, divisions: u32) -> Vec<Sample> {
    let sample = |step: u32| {
        // The last location is the end of the last patch.
        let patch = (step / divisions).min(patches - 1);
        let location = location(step - patch * divisions, divisions);
        Sample {
            first_point: patch,
            coordinate: coordinate(patch, location),
            parts: parts(
                &knots(patch, patches, edges),
                patch as i32 * FULL + location,
            ),
        }
    };
    (0..=patches * divisions).map(sample).collect()
}

/// The location in the patch, in 1/256. The two halves of the patch are symmetrical.
fn location(step: u32, divisions: u32) -> i32 {
    let (step, divisions) = (step as i32, divisions as i32);
    if step * 2 <= divisions {
        FULL * step / divisions
    } else {
        FULL - FULL * (divisions - step) / divisions
    }
}

/// The texture coordinate of a surface that has none.
fn coordinate(patch: u32, location: i32) -> f32 {
    f32::from(patch as u16) + f32::from(location as u16) / 256.0
}

/// The knots after an open edge move to it.
fn knots(patch: u32, patches: u32, edges: u32) -> Knots {
    let (patch, patches) = (patch as i32, patches as i32);
    let start = if edges & OPEN_START == 0 { i32::MIN } else { 0 };
    let end = if edges & OPEN_END == 0 {
        i32::MAX
    } else {
        patches
    };
    [-2, -1, 0, 1, 2, 3].map(|distance| (patch + distance).clamp(start, end))
}

/// The parts for the formula of de Boor. It has three steps, and they make 3, 2 and 1 points.
fn parts(knots: &Knots, at: i32) -> [i32; 6] {
    [(0, 3), (1, 4), (2, 5), (1, 3), (2, 4), (2, 3)]
        .map(|(first, last)| part(at, knots[first], knots[last]))
}

/// The location between two knots, in 1/256 of their distance. The nearer knot gives the rounding.
fn part(at: i32, first: i32, last: i32) -> i32 {
    let (before, after) = (at - first * FULL, last * FULL - at);
    let distance = last - first;
    if before <= after {
        before / distance
    } else {
        FULL - after / distance
    }
}

#[cfg(test)]
mod tests {
    use super::{super::bytes::tests::words, *};

    #[test]
    fn the_bytes_of_a_sample_have_the_sequence_of_the_shader() {
        let sample = Sample {
            first_point: 1,
            coordinate: 0.5,
            parts: [3, 4, 5, -1, 7, 8],
        };
        let mut bytes = Vec::new();
        sample.write(&mut bytes);
        assert_eq!(words(&bytes), [1, 0x3F00_0000, 3, 4, 5, u32::MAX, 7, 8]);
    }
}
