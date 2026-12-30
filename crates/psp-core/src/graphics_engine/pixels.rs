//! The renderer and the memory that it changed. See docs/hardware/graphics-engine.md#renderer.

use super::{
    changes::{Changes, texture_areas},
    command::Command,
    renderer::{ALL, Draw, Renderer},
    state::State,
    unsupported,
};
use crate::{closed_memory::NewerData, fault::Fault, memory::Memory, scanout::Framebuffer};
use std::{cell::RefCell, ops::Range, rc::Rc};

/// The memory has the other handle while it is closed.
#[derive(Default)]
pub struct Pixels(Rc<RefCell<OnGpu>>);

#[derive(Default)]
struct OnGpu {
    renderer: Option<Box<dyn Renderer>>,
    /// The renderer has these areas, and the memory possibly has old pixels.
    changes: Changes,
    /// The first error of a write-back. The memory has old pixels after it, so nothing can use them.
    /// See docs/design.md#closed-graphics-memory
    lost: Option<Fault>,
}

impl Pixels {
    pub fn new(renderer: Box<dyn Renderer>) -> Self {
        Self(Rc::new(RefCell::new(OnGpu {
            renderer: Some(renderer),
            ..OnGpu::default()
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
        pixels.examine()?;
        for area in texture_areas(state, memory.width()) {
            pixels.write_back_all(&area, memory)?;
        }
        pixels.changes.add_draw(state);
        pixels.renderer(command)?.draw(draw, state, memory)
    }

    /// After this, the memory has the pixels of all buffers with an address in this area. A
    /// different part can then also change them.
    pub fn show(&self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.0.borrow_mut().write_back_all(area, memory)
    }

    /// After this, the memory has all pixels.
    pub fn write_back(&self, memory: &mut Memory) -> Result<(), Fault> {
        self.show(&ALL, memory)
    }

    /// Lets a different part use the memory. The first access to the graphics memory gets the
    /// pixels. The GE draws only in this memory. See docs/design.md#closed-graphics-memory
    pub fn release(&self, memory: &mut Memory) {
        if !self.is_in_memory() {
            let areas = self.0.borrow().changes.areas().to_vec();
            memory.close(areas, self.0.clone());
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

    fn examine(&self) -> Result<(), Fault> {
        self.lost.map_or(Ok(()), Err)
    }

    /// Writes all buffers with a common byte.
    fn write_back_all(&mut self, addresses: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.examine()?;
        while let Some(area) = self.changes.take(addresses) {
            if let Some(renderer) = &mut self.renderer {
                let result = renderer.write_back(&area, memory);
                result.inspect_err(|&fault| self.lost = Some(fault))?;
            }
        }
        Ok(())
    }
}

impl NewerData for OnGpu {
    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.write_back_all(area, memory)
    }

    fn show(&mut self, picture: &Framebuffer) -> Result<bool, Fault> {
        match &mut self.renderer {
            Some(renderer) if self.changes.contain(&picture.addresses()) => renderer.show(picture),
            _ => Ok(false),
        }
    }
}
