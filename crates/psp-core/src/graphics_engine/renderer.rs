//! The interface to the program that draws. See docs/hardware/graphics-engine.md#renderer.

use super::state::State;
use crate::{fault::Fault, memory::Memory, scanout::Framebuffer};
use std::ops::Range;

/// All buffers have an address in this area.
pub const ALL: Range<u64> = 0..u64::MAX;

pub trait Renderer {
    /// Draws into the buffers of the state. The memory has their contents from before the first
    /// draw, and the contents of the textures. The renderer changes the memory only to write an
    /// earlier buffer back before it reads a different one.
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault>;

    /// Writes each changed buffer with an address in this area to the memory. After this, the CPU
    /// can change them, so the next draw must read them again. The memory possibly has only this
    /// area, so the renderer must not use other addresses.
    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault>;

    /// Shows the picture without a write-back, if one buffer has all its pixels. If the result is
    /// `false`, nothing changed, and the picture must come from the memory. A renderer can always
    /// say this.
    fn show(&mut self, _: &Framebuffer) -> Result<bool, Fault> {
        Ok(false)
    }
}

pub struct Draw<'a> {
    pub shape: Shape,
    pub vertices: &'a [Vertex],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Primitive(Primitive),
    /// The vertices are in screen coordinates after all calculations. Without through mode, U and V
    /// are 1 at the end of the texture. See docs/hardware/graphics-engine.md#single-vertex.
    Screen(Primitive),
    Surface(Surface),
}

/// A curved surface. The vertices are its control points, one row along U after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    pub kind: SurfaceKind,
    /// The number of control points along U and along V. They are 4 or more.
    pub points: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    Bezier,
    /// The two bits for the edges along U and along V. Bit 0 is the first edge.
    Spline {
        edges: (u32, u32),
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primitive {
    // The sequence is that of the numbers in the commands.
    Points,
    Lines,
    LineStrip,
    Triangles,
    TriangleStrip,
    TriangleFan,
    /// Two vertices are opposite corners.
    Rectangles,
}

impl Primitive {
    /// The number is from a command. 7 is not a primitive.
    pub(super) fn from_number(number: u32) -> Option<Self> {
        Some(match number {
            0 => Self::Points,
            1 => Self::Lines,
            2 => Self::LineStrip,
            3 => Self::Triangles,
            4 => Self::TriangleStrip,
            5 => Self::TriangleFan,
            6 => Self::Rectangles,
            _ => return None,
        })
    }
}

/// A part that the vertex type does not have is 0, but the color is the ambient material.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    /// Screen coordinates in through mode, with a depth of 0 to 65535. If not, model coordinates.
    pub position: [f32; 3],
    /// In model coordinates. The length can be different from 1.
    pub normal: [f32; 3],
    /// In pixels in through mode. If not, before the texture matrix, the scale and the offset.
    pub texture: [f32; 2],
    /// Red, green, blue and alpha.
    pub color: [u8; 4],
    /// For the bone matrices.
    pub weights: [f32; 8],
    /// Only for `Shape::Screen`. For the other shapes, the renderer calculates it.
    pub effects: Effects,
}

/// These change the color after the texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    /// Red, green and blue.
    pub second_color: [u8; 3],
    /// 255 is no fog, and 0 is only fog.
    pub fog: u8,
}

impl Effects {
    pub const NONE: Self = Self {
        second_color: [0; 3],
        fog: 255,
    };
}

impl Default for Effects {
    fn default() -> Self {
        Self::NONE
    }
}
