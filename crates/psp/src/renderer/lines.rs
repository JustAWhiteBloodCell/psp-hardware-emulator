//! Changes lines and points into triangles.
//! See docs/hardware/graphics-engine.md#lines and #points

use super::shapes::{Corner, Ends, Triangle};
use psp_core::graphics_engine::renderer::Vertex;

/// The triangles are larger than the line. Then they contain all its pixels, and the shader
/// `lines.glsl` selects them.
const MARGIN: f32 = 1.0 / 16.0;
/// The distance from the line to a side of its triangles, and from its ends.
const REACH: f32 = 0.5 + MARGIN;

/// A line without a length has no pixels.
pub fn line(ends: &[Vertex; 2], is_smooth: bool) -> Option<[Triangle; 2]> {
    let [mut start, end] = ends.map(Corner::from);
    if !is_smooth {
        start.take_colors(&end);
    }
    let size = [0, 1].map(|axis| end.position[axis] - start.position[axis]);
    let (long, short) = if size[0].abs() > size[1].abs() {
        (0, 1)
    } else {
        (1, 0)
    };
    if size[long] == 0.0 {
        return None;
    }
    let part = REACH / size[long].abs();
    let ends = Ends::Line([start.place(), end.place()]);
    let corner = |part: f32, side: f32| {
        // The vertex shader needs all other values of the ends.
        let nearest = if part < 0.5 { start } else { end };
        let mut position = nearest.position;
        for axis in [0, 1] {
            let from = start.position[axis];
            position[axis] = from + (end.position[axis] - from) * part;
        }
        position[short] += side;
        Corner {
            position,
            ends,
            ..nearest
        }
    };
    Some(quad([
        corner(-part, -REACH),
        corner(-part, REACH),
        corner(1.0 + part, -REACH),
        corner(1.0 + part, REACH),
    ]))
}

/// All corners have the same color, depth and texture coordinates.
pub fn point(vertex: &Vertex) -> [Triangle; 2] {
    let point = Corner::from(*vertex);
    let [x, y, depth] = point.position;
    let corner = |right: f32, down: f32| Corner {
        position: [x.floor() + right, y.floor() + down, depth],
        ..point
    };
    quad([
        corner(0.0, 0.0),
        corner(1.0, 0.0),
        corner(0.0, 1.0),
        corner(1.0, 1.0),
    ])
}

/// The two triangles have the second and the third corner in common.
pub fn quad([first, second, third, last]: [Corner; 4]) -> [Triangle; 2] {
    [[first, second, third], [second, third, last]]
}
