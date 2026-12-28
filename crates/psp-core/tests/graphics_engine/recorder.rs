//! A renderer that does not draw. It keeps a record of its calls.

use psp_core::{
    address::PhysAddr,
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer, Shape, Vertex},
        state::State,
    },
    memory::Memory,
    scanout::Framebuffer,
};
use std::{cell::RefCell, ops::Range, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Draw {
        shape: Shape,
        vertices: Vec<Vertex>,
        target: PhysAddr,
    },
    WriteBack,
}

/// The test keeps one clone, and the engine has the other one.
#[derive(Clone, Default)]
pub struct Recorder {
    calls: Rc<RefCell<Vec<Call>>>,
    written: Rc<RefCell<Vec<Range<u64>>>>,
    shown: Rc<RefCell<Vec<Framebuffer>>>,
    targets: Vec<PhysAddr>,
}

impl Recorder {
    /// The bytes that `write_back` writes to each target in the area.
    pub const PIXEL: [u8; 4] = [1, 2, 3, 4];

    pub fn take(&self) -> Vec<Call> {
        self.calls.take()
    }

    /// The areas of all write-backs after the last call.
    pub fn take_written(&self) -> Vec<Range<u64>> {
        self.written.take()
    }

    pub fn take_shown(&self) -> Vec<Framebuffer> {
        self.shown.take()
    }
}

impl Renderer for Recorder {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, _: &mut Memory) -> Result<(), Fault> {
        let target = state.color_buffer().address;
        if !self.targets.contains(&target) {
            self.targets.push(target);
        }
        self.calls.borrow_mut().push(Call::Draw {
            shape: draw.shape,
            vertices: draw.vertices.to_vec(),
            target,
        });
        Ok(())
    }

    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.calls.borrow_mut().push(Call::WriteBack);
        self.written.borrow_mut().push(area.clone());
        let is_in_area = |target: &mut PhysAddr| area.contains(&target.0.into());
        let mut targets = self.targets.extract_if(.., is_in_area);
        targets.try_for_each(|target| memory.write(target, Self::PIXEL))
    }

    fn show(&mut self, picture: &Framebuffer) -> Result<bool, Fault> {
        self.shown.borrow_mut().push(*picture);
        Ok(true)
    }
}
