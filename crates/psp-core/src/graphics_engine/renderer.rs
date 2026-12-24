//! The interface to the program that draws. See docs/hardware/graphics-engine.md#renderer.

use super::state::State;
use crate::{fault::Fault, memory::Memory};

pub trait Renderer {
    /// Draws into the buffers of the state. The memory has their contents from before the first
    /// draw, and the contents of the textures. The renderer changes the memory only to write an
    /// earlier buffer back before it reads a different one.
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault>;

    /// Writes all changed buffers to the memory. After this, the CPU can change them, so the next
    /// draw must read them again.
    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault>;
}

pub struct Draw<'a> {
    pub primitive: Primitive,
    pub vertices: &'a [Vertex],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primitive {
    Points,
    Lines,
    LineStrip,
    Triangles,
    TriangleStrip,
    TriangleFan,
    /// Two vertices are opposite corners.
    Rectangles,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// Screen coordinates in through mode. The depth is 0 to 65535.
    pub position: [f32; 3],
    /// In pixels in through mode. 0 if the vertex type has no texture coordinates.
    pub texture: [f32; 2],
    /// Red, green, blue and alpha.
    pub color: [u8; 4],
}
