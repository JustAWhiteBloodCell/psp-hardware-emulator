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
    /// The two ends of the line. They are equal if the shape is not a line.
    pub line: [[f32; 2]; 2],
}

impl Corner {
    /// The part is 0 at this corner and 1 at the other one.
    pub fn mix(&self, end: &Self, part: f32) -> Self {
        Self {
            position: mix(self.position, end.position, part),
            texture: mix(self.texture, end.texture, part),
            ..*self
        }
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
            line: [[0.0; 2]; 2],
        }
    }
}

fn mix<const N: usize>(start: [f32; N], end: [f32; N], part: f32) -> [f32; N] {
    std::array::from_fn(|at| start[at] + (end[at] - start[at]) * part)
}

/// In bytes. The shader `clip.comp` writes vertices with the same size, and `shape.vert` reads them.
pub const VERTEX_SIZE: u32 = 18 * 4;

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

/// The second corner gives the color of all pixels.
///
/// If a line from the first to the second corner goes up on the screen, the texture is turned. Then
/// U changes with Y, and V changes with X.
fn rectangle(corners: &[Vertex; 2]) -> [Triangle; 2] {
    let [first, second] = corners.map(Corner::from);
    let is_after = |axis: usize| first.position[axis] < second.position[axis];
    let is_turned = is_after(0) != is_after(1);
    let corner = |x: Corner, y: Corner| {
        let (u, v) = if is_turned { (y, x) } else { (x, y) };
        Corner {
            position: [x.position[0], y.position[1], second.position[2]],
            texture: [u.texture[0], v.texture[1]],
            ..second
        }
    };
    let (top, bottom) = (corner(second, first), corner(first, second));
    [[corner(first, first), top, bottom], [bottom, top, second]]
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
            let [[x0, y0], [x1, y1]] = corner.line;
            [
                x, y, depth, red, green, blue, alpha, u, v, 1.0, red_2, green_2, blue_2, fog, x0,
                y0, x1, y1,
            ]
        })
        .flat_map(f32::to_ne_bytes)
        .collect()
}
