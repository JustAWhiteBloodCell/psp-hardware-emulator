//! Looks at each draw of one frame. See docs/design.md#draws-of-a-pixel

use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{ALL, Draw, Renderer},
        state::State,
    },
    memory::Memory,
    scanout::Framebuffer,
};
use std::{
    cell::{Cell, RefCell},
    fmt,
    ops::Range,
    rc::Rc,
};

/// The run tells the frame, and `WatchingRenderer` tells the draws. The text is for the end of the run.
pub trait DrawWatch: fmt::Display {
    /// The first frame of a run has the number 1.
    fn start_frame(&self, frame: u64);

    /// The watch needs the draws of this frame.
    fn is_on(&self) -> bool;

    /// The bytes that a draw can change. A state without them gives nothing.
    fn read(&self, state: &State, memory: &Memory) -> Option<Vec<u8>>;

    /// The bytes are from before and after the draw.
    fn add_draw(&self, draw: &Draw<'_>, state: &State, bytes: Option<[Vec<u8>; 2]>);
}

/// What a watch found in its frame.
pub struct Record<T> {
    frame: u64,
    is_on: Cell<bool>,
    /// Nothing if the frame did not run.
    found: RefCell<Option<Found<T>>>,
}

#[derive(Default)]
struct Found<T> {
    draws: u64,
    result: T,
}

impl<T: Default> Record<T> {
    pub fn new(frame: u64) -> Self {
        Self {
            frame,
            is_on: Cell::new(false),
            found: RefCell::new(None),
        }
    }

    /// If the frame runs again, the new result replaces the old one.
    pub fn start_frame(&self, frame: u64) {
        self.is_on.set(frame == self.frame);
        if self.is_on.get() {
            self.found.replace(Some(Found::default()));
        }
    }

    pub fn is_on(&self) -> bool {
        self.is_on.get()
    }

    /// The function gets the number of the draw. The first draw has the number 1.
    pub fn add_draw(&self, add: impl FnOnce(u64, &mut T)) {
        let mut found = self.found.borrow_mut();
        let Found { draws, result } = found.get_or_insert_default();
        *draws += 1;
        add(*draws, result);
    }

    /// Without the frame, the result is the default.
    pub fn look<R>(&self, look: impl FnOnce(&T) -> R) -> R {
        match &*self.found.borrow() {
            None => look(&T::default()),
            Some(found) => look(&found.result),
        }
    }

    /// The function writes the text for the number of draws and the result.
    pub fn write(
        &self,
        text: &mut fmt::Formatter<'_>,
        name: &str,
        result: impl FnOnce(&mut fmt::Formatter<'_>, u64, &T) -> fmt::Result,
    ) -> fmt::Result {
        write!(text, "{name} in frame {}: ", self.frame)?;
        match &*self.found.borrow() {
            None => write!(text, "this frame did not run"),
            Some(Found { draws: 0, .. }) => write!(text, "there was no draw"),
            Some(found) => result(text, found.draws, &found.result),
        }
    }
}

/// Gives all work to a different renderer. In the frame of the watch, the memory has the pixels after
/// each draw.
pub struct WatchingRenderer {
    renderer: Box<dyn Renderer>,
    watch: Rc<dyn DrawWatch>,
}

impl WatchingRenderer {
    pub fn new(renderer: Box<dyn Renderer>, watch: Rc<dyn DrawWatch>) -> Self {
        Self { renderer, watch }
    }
}

impl Renderer for WatchingRenderer {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        if !self.watch.is_on() {
            return self.renderer.draw(draw, state, memory);
        }
        self.renderer.write_back(&ALL, memory)?;
        let old = self.watch.read(state, memory);
        self.renderer.draw(draw, state, memory)?;
        self.renderer.write_back(&ALL, memory)?;
        let new = self.watch.read(state, memory);
        let bytes = old.zip(new).map(|(old, new)| [old, new]);
        self.watch.add_draw(draw, state, bytes);
        Ok(())
    }

    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.renderer.write_back(area, memory)
    }

    fn show(&mut self, picture: &Framebuffer) -> Result<bool, Fault> {
        self.renderer.show(picture)
    }
}
