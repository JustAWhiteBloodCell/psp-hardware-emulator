//! Gives the draw commands to the renderer. See docs/hardware/graphics-engine.md#renderer.

use super::{
    command::Command,
    renderer::{Draw, Primitive, Renderer},
    state::State,
    unsupported, vertices,
};
use crate::{fault::Fault, memory::Memory};

#[derive(Default)]
pub struct Drawing {
    renderer: Option<Box<dyn Renderer>>,
    /// The renderer has pixels that the memory does not have.
    has_changes: bool,
}

impl Drawing {
    pub fn new(renderer: Box<dyn Renderer>) -> Self {
        Self {
            renderer: Some(renderer),
            has_changes: false,
        }
    }

    /// Returns the address after the vertices.
    pub fn draw(
        &mut self,
        command: Command,
        address: u32,
        state: &State,
        memory: &Memory,
    ) -> Result<u32, Fault> {
        let renderer = self
            .renderer
            .as_mut()
            .ok_or_else(|| unsupported("the draw command", command.0))?;
        let primitive = primitive(command)?;
        let (vertices, next) = vertices::decode(state, address, command.count(), memory)?;
        let draw = Draw {
            primitive,
            vertices: &vertices,
        };
        self.has_changes = true;
        renderer.draw(&draw, state, memory)?;
        Ok(next)
    }

    /// After this, the memory has all pixels.
    pub fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        match &mut self.renderer {
            Some(renderer) if std::mem::take(&mut self.has_changes) => renderer.write_back(memory),
            _ => Ok(()),
        }
    }
}

fn primitive(command: Command) -> Result<Primitive, Fault> {
    Ok(match command.argument() >> 16 & 7 {
        0 => Primitive::Points,
        1 => Primitive::Lines,
        2 => Primitive::LineStrip,
        3 => Primitive::Triangles,
        4 => Primitive::TriangleStrip,
        5 => Primitive::TriangleFan,
        6 => Primitive::Rectangles,
        _ => return Err(unsupported("the primitive of the command", command.0)),
    })
}
