//! Gives the draw commands to the renderer. See docs/hardware/graphics-engine.md#renderer.

use super::{
    DEVICE,
    changes::Changes,
    command::Command,
    renderer::{Draw, Primitive, Renderer, Shape},
    state::State,
    unsupported,
    vertices::Addresses,
};
use crate::{
    fault::Fault,
    memory::Memory,
    warning::{Warning, Warnings},
};

pub struct Drawing {
    renderer: Option<Box<dyn Renderer>>,
    /// The renderer has pixels that the memory does not have.
    changes: Changes,
    warnings: Warnings,
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            renderer: None,
            changes: Changes::default(),
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl Drawing {
    pub fn new(renderer: Box<dyn Renderer>) -> Self {
        Self {
            renderer: Some(renderer),
            ..Self::default()
        }
    }

    pub fn warnings(&self) -> &[Warning] {
        self.warnings.list()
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
        let shape = Shape::Primitive(primitive(command)?);
        let vertices = addresses.read(command.count(), state, memory)?;
        let draw = Draw {
            shape,
            vertices: &vertices,
        };
        self.changes.add_draw(state);
        renderer.draw(&draw, state, memory)
    }

    /// A list that sets all commands to 0 draws a point by accident. This does not draw it.
    /// See docs/hardware/graphics-engine.md#single-vertex
    pub fn draw_single_vertex(&mut self, command: Command, state: &State) -> Result<(), Fault> {
        if !state.has_empty_single_vertex() {
            return Err(unsupported("the draw command", command.0));
        }
        self.warnings
            .add("did not draw the single vertex", command.0);
        Ok(())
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
