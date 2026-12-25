//! The renderer and the memory that it changed. See docs/hardware/graphics-engine.md#renderer.

use super::{
    changes::Changes,
    command::Command,
    renderer::{Draw, Renderer},
    state::State,
    unsupported,
};
use crate::{closed_memory::NewerData, fault::Fault, memory::Memory};
use std::{cell::RefCell, ops::Range, rc::Rc};

/// The memory has the other handle while it is closed.
#[derive(Default)]
pub struct Pixels(Rc<RefCell<OnGpu>>);

#[derive(Default)]
struct OnGpu {
    renderer: Option<Box<dyn Renderer>>,
    /// The renderer has pixels that the memory does not have.
    changes: Changes,
}

impl Pixels {
    pub fn new(renderer: Box<dyn Renderer>) -> Self {
        Self(Rc::new(RefCell::new(OnGpu {
            renderer: Some(renderer),
            changes: Changes::default(),
        })))
    }

    /// Without a renderer, a draw command is a fault.
    pub fn check_renderer(&self, command: Command) -> Result<(), Fault> {
        self.0.borrow_mut().renderer(command).map(|_| ())
    }

    pub fn draw(
        &self,
        command: Command,
        draw: &Draw<'_>,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        let mut pixels = self.0.borrow_mut();
        if pixels.changes.are_in_texture(state) {
            pixels.write_back(memory)?;
        }
        pixels.changes.add_draw(state);
        pixels.renderer(command)?.draw(draw, state, memory)
    }

    /// The engine reads this area next, and it needs the new pixels.
    pub fn show(&self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        let mut pixels = self.0.borrow_mut();
        if pixels.changes.overlap(area) {
            pixels.write_back(memory)?;
        }
        Ok(())
    }

    /// After this, the memory has all pixels.
    pub fn write_back(&self, memory: &mut Memory) -> Result<(), Fault> {
        self.0.borrow_mut().write_back(memory)
    }

    /// Lets a different part use the memory. The first access to the graphics memory gets the
    /// pixels. The GE draws only in this memory. See docs/design.md#closed-graphics-memory
    pub fn release(&self, memory: &mut Memory) {
        if !self.is_in_memory() {
            memory.close(self.0.clone());
        }
    }

    pub fn is_in_memory(&self) -> bool {
        self.0.borrow().changes.is_empty()
    }
}

impl OnGpu {
    fn renderer(&mut self, command: Command) -> Result<&mut Box<dyn Renderer>, Fault> {
        let renderer = self.renderer.as_mut();
        renderer.ok_or_else(|| unsupported("the draw command", command.0))
    }
}

impl NewerData for OnGpu {
    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        match &mut self.renderer {
            Some(renderer) if self.changes.take() => renderer.write_back(memory),
            _ => Ok(()),
        }
    }
}
