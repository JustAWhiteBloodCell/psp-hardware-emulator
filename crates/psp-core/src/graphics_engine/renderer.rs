//! The interface to the program that draws. See docs/hardware/graphics-engine.md#renderer.

use super::state::State;
use crate::{fault::Fault, memory::Memory};

pub trait Renderer {
    /// Draws into the buffers of the state. The memory has their contents from before the first
    /// draw, and the contents of the textures.
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &Memory) -> Result<(), Fault>;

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
    /// Screen coordinates in through mode.
    pub position: [f32; 3],
}
