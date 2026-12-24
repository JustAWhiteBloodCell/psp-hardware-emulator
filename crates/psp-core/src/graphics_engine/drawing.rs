//! Gives the draw commands to the renderer. See docs/hardware/graphics-engine.md#renderer.

use super::{
    changes::Changes,
    command::Command,
    renderer::{Draw, Primitive, Renderer},
    state::State,
    unsupported,
    vertices::Addresses,
};
use crate::{fault::Fault, memory::Memory};

#[derive(Default)]
pub struct Drawing {
    renderer: Option<Box<dyn Renderer>>,
    /// The renderer has pixels that the memory does not have.
    changes: Changes,
}

impl Drawing {
    pub fn new(renderer: Box<dyn Renderer>) -> Self {
        Self {
            renderer: Some(renderer),
            changes: Changes::default(),
        }
    }

    pub fn draw(
        &mut self,
        command: Command,
        addresses: &mut Addresses,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        if self.changes.are_in_texture(state) {
            self.write_back(memory)?;
        }
        let renderer = self
            .renderer
            .as_mut()
            .ok_or_else(|| unsupported("the draw command", command.0))?;
        let primitive = primitive(command)?;
        let vertices = addresses.read(command.count(), state, memory)?;
        let draw = Draw {
            primitive,
            vertices: &vertices,
        };
        self.changes.add_draw(state);
        renderer.draw(&draw, state, memory)
    }

    /// After this, the memory has all pixels.
    pub fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        match &mut self.renderer {
            Some(renderer) if self.changes.take() => renderer.write_back(memory),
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
