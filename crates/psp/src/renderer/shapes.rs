//! Changes each primitive into triangles. See docs/hardware/graphics-engine.md#shapes.

use super::lines;
use psp_core::graphics_engine::renderer::{Draw, Primitive, Vertex};
use sdl3::gpu::{VertexAttribute, VertexBufferDescription, VertexElementFormat, VertexInputRate};

pub type Triangle = [Vertex; 3];

const POSITION_SIZE: u32 = 12;
const LARGEST_DEPTH: f32 = 65535.0;
const TEXTURE_START: u32 = POSITION_SIZE + 4;
const VERTEX_SIZE: u32 = TEXTURE_START + 8;

/// All triangles of a strip or a fan have the direction of the first one.
pub fn triangles(draw: &Draw<'_>, is_smooth: bool) -> Vec<Triangle> {
    let vertices = draw.vertices;
    let mut triangles: Vec<Triangle> = match draw.primitive {
        Primitive::Triangles => vertices.as_chunks().0.to_vec(),
        Primitive::TriangleStrip => strip(vertices),
        Primitive::TriangleFan => fan(vertices),
        Primitive::Rectangles => vertices.as_chunks().0.iter().flat_map(rectangle).collect(),
        Primitive::Points => vertices.iter().flat_map(lines::point).collect(),
        Primitive::Lines => {
            let ends = vertices.as_chunks().0.iter();
            ends.filter_map(lines::line).flatten().collect()
        }
        Primitive::LineStrip => {
            let ends = vertices.array_windows();
            ends.filter_map(lines::line).flatten().collect()
        }
    };
    if !is_smooth {
        for triangle in &mut triangles {
            let color = triangle[2].color;
            for vertex in triangle {
                vertex.color = color;
            }
        }
    }
    triangles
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
///
/// If a line from the first to the second corner goes up on the screen, the texture is turned. Then
/// U changes with Y, and V changes with X.
fn rectangle(&[first, second]: &[Vertex; 2]) -> [Triangle; 2] {
    let is_after = |axis: usize| first.position[axis] < second.position[axis];
    let is_turned = is_after(0) != is_after(1);
    let corner = |x: Vertex, y: Vertex| {
        let (u, v) = if is_turned { (y, x) } else { (x, y) };
        Vertex {
            position: [x.position[0], y.position[1], second.position[2]],
            texture: [u.texture[0], v.texture[1]],
            ..second
        }
    };
    let (top, bottom) = (corner(second, first), corner(first, second));
    [[corner(first, first), top, bottom], [bottom, top, second]]
}

/// The data for the vertex shader.
pub fn bytes(triangles: &[Triangle]) -> Vec<u8> {
    let vertices = triangles.as_flattened().iter();
    vertices
        .flat_map(|vertex| {
            let [x, y, depth] = vertex.position;
            let [x, y, depth] = [x, y, depth / LARGEST_DEPTH].map(f32::to_ne_bytes);
            let [u, v] = vertex.texture.map(f32::to_ne_bytes);
            [x, y, depth, vertex.color, u, v].into_iter().flatten()
        })
        .collect()
}

pub fn vertex_buffer() -> VertexBufferDescription {
    VertexBufferDescription::new()
        .with_slot(0)
        .with_pitch(VERTEX_SIZE)
        .with_input_rate(VertexInputRate::Vertex)
}

pub fn vertex_attributes() -> [VertexAttribute; 3] {
    [
        VertexAttribute::new()
            .with_location(0)
            .with_format(VertexElementFormat::Float3),
        VertexAttribute::new()
            .with_location(1)
            .with_format(VertexElementFormat::Ubyte4Norm)
            .with_offset(POSITION_SIZE),
        VertexAttribute::new()
            .with_location(2)
            .with_format(VertexElementFormat::Float2)
            .with_offset(TEXTURE_START),
    ]
}
