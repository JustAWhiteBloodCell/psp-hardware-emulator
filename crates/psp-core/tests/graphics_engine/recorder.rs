//! A renderer that does not draw. It keeps a record of its calls.

use psp_core::{
    address::PhysAddr,
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Primitive, Renderer, Vertex},
        state::State,
    },
    memory::Memory,
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Draw {
        primitive: Primitive,
        positions: Vec<[f32; 3]>,
        target: PhysAddr,
    },
    WriteBack,
}

/// The test keeps one clone, and the engine has the other one.
#[derive(Clone, Default)]
pub struct Recorder {
    calls: Rc<RefCell<Vec<Call>>>,
    target: Option<PhysAddr>,
}

impl Recorder {
    /// The bytes that `write_back` writes to the target of the last draw.
    pub const PIXEL: [u8; 4] = [1, 2, 3, 4];

    pub fn take(&self) -> Vec<Call> {
        self.calls.take()
    }
}

impl Renderer for Recorder {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, _: &Memory) -> Result<(), Fault> {
        let target = state.color_buffer().address;
        self.target = Some(target);
        self.calls.borrow_mut().push(Call::Draw {
            primitive: draw.primitive,
            positions: draw.vertices.iter().map(position).collect(),
            target,
        });
        Ok(())
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.calls.borrow_mut().push(Call::WriteBack);
        match self.target.take() {
            Some(target) => memory.write(target, Self::PIXEL),
            None => Ok(()),
        }
    }
}

fn position(vertex: &Vertex) -> [f32; 3] {
    vertex.position
}
