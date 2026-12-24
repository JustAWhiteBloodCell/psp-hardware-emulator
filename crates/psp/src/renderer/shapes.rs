//! Changes each primitive into triangles. See docs/hardware/graphics-engine.md#shapes.

use super::switches::unsupported;
use psp_core::{
    fault::Fault,
    graphics_engine::renderer::{Draw, Primitive, Vertex},
};
use sdl3::gpu::{VertexAttribute, VertexBufferDescription, VertexElementFormat, VertexInputRate};

type Triangle = [Vertex; 3];

const POSITION_SIZE: u32 = 8;
const VERTEX_SIZE: u32 = POSITION_SIZE + 4;

/// All triangles of a strip or a fan have the direction of the first one.
pub fn triangles(draw: &Draw<'_>, is_smooth: bool) -> Result<Vec<Triangle>, Fault> {
    let vertices = draw.vertices;
    let mut triangles: Vec<Triangle> = match draw.primitive {
        Primitive::Triangles => vertices.as_chunks().0.to_vec(),
        Primitive::TriangleStrip => strip(vertices),
        Primitive::TriangleFan => fan(vertices),
        Primitive::Rectangles => vertices.as_chunks().0.iter().flat_map(rectangle).collect(),
        Primitive::Points => return Err(unsupported("points", 0)),
        Primitive::Lines => return Err(unsupported("lines", 1)),
        Primitive::LineStrip => return Err(unsupported("lines", 2)),
    };
    if !is_smooth {
        for triangle in &mut triangles {
            let color = triangle[2].color;
            for vertex in triangle {
                vertex.color = color;
            }
        }
    }
    Ok(triangles)
}

/// The last vertex must stay the last one, because it gives the color.
fn strip(vertices: &[Vertex]) -> Vec<Triangle> {
    let corners = vertices.array_windows().enumerate();
    corners
        .map(|(index, &[first, second, third])| {
            if index % 2 == 0 {
                [first, second, third]
            } else {
                [second, first, third]
            }
        })
        .collect()
}

fn fan(vertices: &[Vertex]) -> Vec<Triangle> {
    let Some((&center, rest)) = vertices.split_first() else {
        return Vec::new();
    };
    let sides = rest.array_windows();
    sides
        .map(|&[second, third]| [center, second, third])
        .collect()
}

/// The second corner gives the color of all pixels.
fn rectangle(&[first, second]: &[Vertex; 2]) -> [Triangle; 2] {
    let corner = |x: Vertex, y: Vertex| Vertex {
        position: [x.position[0], y.position[1], second.position[2]],
        ..second
    };
    let (top, bottom) = (corner(second, first), corner(first, second));
    [[corner(first, first), top, bottom], [bottom, top, second]]
}

/// The data for the vertex shader.
pub fn bytes(triangles: &[Triangle]) -> Vec<u8> {
    let vertices = triangles.as_flattened().iter();
    vertices
        .flat_map(|vertex| {
            let [x, y, _] = vertex.position.map(f32::to_ne_bytes);
            [x, y, vertex.color].into_iter().flatten()
        })
        .collect()
}

pub fn vertex_buffer() -> VertexBufferDescription {
    VertexBufferDescription::new()
        .with_slot(0)
        .with_pitch(VERTEX_SIZE)
        .with_input_rate(VertexInputRate::Vertex)
}

pub fn vertex_attributes() -> [VertexAttribute; 2] {
    [
        VertexAttribute::new()
            .with_location(0)
            .with_format(VertexElementFormat::Float2),
        VertexAttribute::new()
            .with_location(1)
            .with_format(VertexElementFormat::Ubyte4Norm)
            .with_offset(POSITION_SIZE),
    ]
}
