//! Changes lines and points into triangles.
//! See docs/hardware/graphics-engine.md#lines and #points

use super::shapes::{Corner, Triangle};
use psp_core::graphics_engine::renderer::Vertex;

/// The triangles are larger than the line. Then they contain all its pixels, and the shader
/// `lines.glsl` selects them.
const MARGIN: f32 = 1.0 / 16.0;
/// The distance from the line to a side of its triangles, and from its ends.
const REACH: f32 = 0.5 + MARGIN;

/// The values continue after the ends of the line. A line without a length has no pixels.
pub fn line(ends: &[Vertex; 2], is_smooth: bool) -> Option<[Triangle; 2]> {
    let [mut start, end] = ends.map(|vertex| on_a_step(Corner::from(vertex)));
    if !is_smooth {
        start.color = end.color;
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
    let line = [start.position, end.position].map(|[x, y, _]| [x, y]);
    let corner = |part: f32, side: f32| {
        let mut corner = start.mix(&end, part);
        // The vertex shader needs the colors of the ends.
        corner.color = if part < 0.5 { start.color } else { end.color };
        corner.position[short] += side;
        corner.line = line;
        corner
    };
    Some(quad([
        corner(-part, -REACH),
        corner(-part, REACH),
        corner(1.0 + part, -REACH),
        corner(1.0 + part, REACH),
    ]))
}

/// The GE uses 1/16 pixel.
fn on_a_step(mut corner: Corner) -> Corner {
    let [x, y, depth] = corner.position;
    corner.position = [(x * 16.0).floor() / 16.0, (y * 16.0).floor() / 16.0, depth];
    corner
}

/// All corners have the same color, depth and texture coordinates.
pub fn point(vertex: &Vertex) -> [Triangle; 2] {
    let [x, y, depth] = vertex.position;
    let corner = |right: f32, down: f32| Corner {
        position: [x.floor() + right, y.floor() + down, depth],
        ..Corner::from(*vertex)
    };
    quad([
        corner(0.0, 0.0),
        corner(1.0, 0.0),
        corner(0.0, 1.0),
        corner(1.0, 1.0),
    ])
}

/// The two triangles have the second and the third corner in common.
fn quad([first, second, third, last]: [Corner; 4]) -> [Triangle; 2] {
    [[first, second, third], [second, third, last]]
}
