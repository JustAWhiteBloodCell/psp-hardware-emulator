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
    let line = [start.position, end.position].map(|[x, y, _]| [x, y]);
    let corner = |part: f32, side: f32| {
        let mut corner = start.mix(&end, part);
        // The vertex shader needs the colors of the ends.
        let nearest = if part < 0.5 { &start } else { &end };
        corner.color = nearest.color;
        corner.effects = nearest.effects;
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
fn quad([first, second, third, last]: [Corner; 4]) -> [Triangle; 2] {
    [[first, second, third], [second, third, last]]
}
