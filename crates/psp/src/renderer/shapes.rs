//! Changes each primitive into triangles. See docs/hardware/graphics-engine.md#shapes.

use super::lines;
use psp_core::graphics_engine::renderer::{Primitive, Vertex};

pub type Triangle = [Corner; 3];

/// A corner of a triangle for the GPU. The values can be outside the limits of the PSP, because the
/// triangles of a line are longer than the line.
#[derive(Clone, Copy)]
pub struct Corner {
    pub position: [f32; 3],
    /// 255 is the full color.
    pub color: [f32; 4],
    pub texture: [f32; 2],
    /// The second color and the fog. 255 is no fog.
    pub effects: [f32; 4],
    pub ends: Ends,
}

/// The shader `ends.glsl` has the numbers of these kinds. Each end is X and Y of a vertex.
#[derive(Clone, Copy)]
pub enum Ends {
    None,
    Line([[f32; 2]; 2]),
    /// Two opposite corners.
    Rectangle([[f32; 2]; 2]),
}

impl Ends {
    /// The two ends and the kind.
    fn numbers(self) -> ([[f32; 2]; 2], f32) {
        match self {
            Self::None => ([[0.0; 2]; 2], 0.0),
            Self::Line(ends) => (ends, 1.0),
            Self::Rectangle(ends) => (ends, 2.0),
        }
    }
}

impl Corner {
    pub fn place(&self) -> [f32; 2] {
        let [x, y, _] = self.position;
        [x, y]
    }

    /// For flat shading. The fog still changes from corner to corner.
    pub fn take_colors(&mut self, last: &Self) {
        self.color = last.color;
        self.effects[..3].copy_from_slice(&last.effects[..3]);
    }
}

/// The GE keeps 1/16 pixel, and it goes toward 0.
/// See docs/hardware/graphics-engine.md#vertex-type
impl From<Vertex> for Corner {
    fn from(vertex: Vertex) -> Self {
        let [x, y, depth] = vertex.position;
        let [red, green, blue] = vertex.effects.second_color;
        let step = |value: f32| (value * 16.0).trunc() / 16.0;
        Self {
            position: [step(x), step(y), depth],
            color: vertex.color.map(f32::from),
            texture: vertex.texture,
            effects: [red, green, blue, vertex.effects.fog].map(f32::from),
            ends: Ends::None,
        }
    }
}

/// In bytes. The shader `clip.comp` writes vertices with the same size, and `shape.vert` reads them.
pub const VERTEX_SIZE: u32 = 19 * 4;

/// In bytes. After all vertices, `clip.comp` writes X and Y of each one again for the CPU.
/// See docs/design.md#positions-from-the-gpu
pub const POSITION_SIZE: u32 = 2 * 4;

/// The number of triangles for each shape of the primitive.
pub fn size(primitive: Primitive) -> usize {
    match primitive {
        Primitive::Triangles | Primitive::TriangleStrip | Primitive::TriangleFan => 1,
        Primitive::Points | Primitive::Lines | Primitive::LineStrip | Primitive::Rectangles => 2,
    }
}

/// All triangles of a strip or a fan have the direction of the first one.
pub fn triangles(primitive: Primitive, vertices: &[Vertex], is_smooth: bool) -> Vec<Triangle> {
    let line = |ends| lines::line(ends, is_smooth);
    let mut triangles: Vec<Triangle> = match primitive {
        Primitive::Triangles => corners(vertices.as_chunks().0),
        Primitive::TriangleStrip => corners(&strip(vertices)),
        Primitive::TriangleFan => corners(&fan(vertices)),
        Primitive::Rectangles => vertices.as_chunks().0.iter().flat_map(rectangle).collect(),
        Primitive::Points => vertices.iter().flat_map(lines::point).collect(),
        Primitive::Lines => {
            let ends = vertices.as_chunks().0.iter();
            ends.filter_map(line).flatten().collect()
        }
        Primitive::LineStrip => {
            let ends = vertices.array_windows();
            ends.filter_map(line).flatten().collect()
        }
    };
    if !is_smooth {
        for triangle in &mut triangles {
            let last = triangle[2];
            for vertex in triangle {
                vertex.take_colors(&last);
            }
        }
    }
    triangles
}

fn corners(triangles: &[[Vertex; 3]]) -> Vec<Triangle> {
    triangles
        .iter()
        .map(|corners| corners.map(Corner::from))
        .collect()
}

/// The last vertex must stay the last one, because it gives the color.
pub fn strip<T: Copy>(vertices: &[T]) -> Vec<[T; 3]> {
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

pub fn fan<T: Copy>(vertices: &[T]) -> Vec<[T; 3]> {
    let Some((&center, rest)) = vertices.split_first() else {
        return Vec::new();
    };
    let sides = rest.array_windows();
    sides
        .map(|&[second, third]| [center, second, third])
        .collect()
}

/// The second corner gives the color of all pixels. The vertex shader calculates the texture
/// coordinates from those of the two vertices. The first corner of each triangle has those of the first
/// vertex, and the last corner has those of the second one.
fn rectangle(corners: &[Vertex; 2]) -> [Triangle; 2] {
    let [first, second] = corners.map(Corner::from);
    let ends = Ends::Rectangle([first.place(), second.place()]);
    let corner = |x: Corner, y: Corner| Corner {
        position: [x.position[0], y.position[1], second.position[2]],
        // Y selects the two corners with the values of this vertex.
        texture: y.texture,
        ends,
        ..second
    };
    lines::quad([
        corner(first, first),
        corner(second, first),
        corner(first, second),
        corner(second, second),
    ])
}

/// The data for the vertex shader.
pub fn bytes<'a>(triangles: impl Iterator<Item = &'a Triangle>) -> Vec<u8> {
    triangles
        .flatten()
        .flat_map(|corner| {
            let [x, y, depth] = corner.position;
            let [red, green, blue, alpha] = corner.color.map(|part| part / 255.0);
            let [u, v] = corner.texture;
            let [red_2, green_2, blue_2, fog] = corner.effects.map(|part| part / 255.0);
            let ([[x0, y0], [x1, y1]], kind) = corner.ends.numbers();
            [
                x, y, depth, red, green, blue, alpha, u, v, 1.0, red_2, green_2, blue_2, fog, x0,
                y0, x1, y1, kind,
            ]
        })
        .flat_map(f32::to_ne_bytes)
        .collect()
}
