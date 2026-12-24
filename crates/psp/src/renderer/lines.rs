//! Changes lines and points into triangles.
//! See docs/hardware/graphics-engine.md#lines-and-points

use super::shapes::Triangle;
use psp_core::graphics_engine::renderer::Vertex;

/// One step of the coordinates in the GE.
const SMALLEST_STEP: f32 = 1.0 / 16.0;
/// The smallest step of the coordinates in the GPU. Without it, the center of a pixel can be exactly
/// on a side of the shape.
const NUDGE: f32 = 1.0 / 256.0;

/// A line has a width of one pixel along its shorter axis. Without a length, it has no pixels.
pub fn line(&[start, end]: &[Vertex; 2]) -> Option<[Triangle; 2]> {
    let length = |axis: usize| end.position[axis] - start.position[axis];
    let (long, short) = if length(0).abs() < length(1).abs() {
        (1, 0)
    } else {
        (0, 1)
    };
    let steps = length(long).abs();
    if steps == 0.0 {
        return None;
    }
    // The GE calculates a pixel at its side, and the GPU at its center.
    let half_step = length(short) / steps / 2.0;
    let goes_back = length(short) < 0.0;
    let offset = NUDGE - half_step - if goes_back { SMALLEST_STEP } else { 0.0 };
    let corner = |vertex: Vertex, side: f32| {
        let mut corner = vertex;
        corner.position[short] += offset + side;
        corner
    };
    let [first, second] = [start, end].map(|vertex| [corner(vertex, -0.5), corner(vertex, 0.5)]);
    // The last vertex of each triangle gives the color for flat shading.
    Some([
        [first[0], first[1], second[0]],
        [first[1], second[0], second[1]],
    ])
}

/// All corners have the same color, depth and texture coordinates.
pub fn point(vertex: &Vertex) -> [Triangle; 2] {
    let corner = |right: f32, down: f32| {
        let [x, y, depth] = vertex.position;
        Vertex {
            position: [x.floor() + right, y.floor() + down, depth],
            ..*vertex
        }
    };
    let (top, bottom) = (corner(1.0, 0.0), corner(0.0, 1.0));
    [
        [corner(0.0, 0.0), top, bottom],
        [bottom, top, corner(1.0, 1.0)],
    ]
}
