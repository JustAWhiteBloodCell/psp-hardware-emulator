//! Finds the draws that change one pixel in one frame. See docs/design.md#draws-of-a-pixel

use crate::presses;
use psp_core::{
    address::PhysAddr,
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer, Shape},
        state::{ColorBuffer, State},
    },
    memory::Memory,
};
use std::{
    cell::{Cell, RefCell},
    fmt,
    rc::Rc,
};

/// The GE has 10 bits for a position on the screen.
const POSITIONS: u32 = 1024;

/// The run tells the frame, and the renderer tells the draws.
pub struct PixelWatch {
    x: u32,
    y: u32,
    frame: u64,
    is_on: Cell<bool>,
    /// Nothing if the frame did not run.
    result: RefCell<Option<Record>>,
}

#[derive(Default)]
struct Record {
    draws: u64,
    changes: Vec<String>,
}

impl PixelWatch {
    /// The first frame of a run has the number 1.
    pub fn new(x: &str, y: &str, frame: &str) -> Result<Self, String> {
        Ok(Self {
            x: position("X", x)?,
            y: position("Y", y)?,
            frame: presses::frame("FRAME", frame)?,
            is_on: Cell::new(false),
            result: RefCell::default(),
        })
    }

    /// If the frame runs again, the new result replaces the old one.
    pub fn start_frame(&self, frame: u64) {
        self.is_on.set(frame == self.frame);
        if self.is_on.get() {
            self.result.replace(Some(Record::default()));
        }
    }

    /// The bytes of the pixel. A buffer that does not have the pixel gives nothing.
    fn read(&self, buffer: ColorBuffer, memory: &Memory) -> Option<Vec<u8>> {
        if self.x >= buffer.stride {
            return None;
        }
        let size = buffer.format.size();
        let offset = (self.y * buffer.stride + self.x) * size as u32;
        let bytes = memory.slice(PhysAddr(buffer.address.0 + offset), size);
        bytes.ok().map(<[u8]>::to_vec)
    }

    fn add_draw(&self, text: impl FnOnce() -> Option<String>) {
        let mut result = self.result.borrow_mut();
        let record = result.get_or_insert_default();
        record.draws += 1;
        if let Some(text) = text() {
            record
                .changes
                .push(format!("draw {}: {text}", record.draws));
        }
    }
}

impl fmt::Display for PixelWatch {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        let result = self.result.borrow();
        for change in result.iter().flat_map(|record| &record.changes) {
            writeln!(text, "{change}")?;
        }
        let Self { x, y, frame, .. } = self;
        write!(text, "pixel ({x}, {y}) in frame {frame}: ")?;
        match &*result {
            None => write!(text, "this frame did not run"),
            Some(Record { draws: 0, .. }) => write!(text, "there was no draw"),
            Some(Record { draws, changes }) => {
                write!(text, "{} of {draws} draws changed it", changes.len())
            }
        }
    }
}

/// Gives all work to a different renderer. In the frame of the user, the memory has the pixels after
/// each draw.
pub struct WatchingRenderer<R> {
    renderer: R,
    watch: Rc<PixelWatch>,
}

impl<R> WatchingRenderer<R> {
    pub fn new(renderer: R, watch: Rc<PixelWatch>) -> Self {
        Self { renderer, watch }
    }
}

impl<R: Renderer> Renderer for WatchingRenderer<R> {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        if !self.watch.is_on.get() {
            return self.renderer.draw(draw, state, memory);
        }
        let buffer = state.color_buffer();
        self.renderer.write_back(memory)?;
        let old = self.watch.read(buffer, memory);
        self.renderer.draw(draw, state, memory)?;
        self.renderer.write_back(memory)?;
        let new = self.watch.read(buffer, memory);
        self.watch.add_draw(|| {
            let (old, new) = (old?, new?);
            let colors = format!("{} -> {}", number(&old), number(&new));
            (old != new).then(|| format!("{colors}, {}", describe(draw, state)))
        });
        Ok(())
    }

    fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        self.renderer.write_back(memory)
    }
}

fn position(name: &str, text: &str) -> Result<u32, String> {
    let number = text
        .parse()
        .map_err(|error| format!("{name} is {text}: {error}"))?;
    if number < POSITIONS {
        Ok(number)
    } else {
        Err(format!(
            "{name} is {text}, but it must be less than {POSITIONS}"
        ))
    }
}

/// The lowest byte is the first one.
fn number(bytes: &[u8]) -> String {
    bytes.iter().rev().fold(String::from("0x"), |digits, byte| {
        digits + &format!("{byte:02X}")
    })
}

/// The parts of the state that usually explain a wrong pixel.
fn describe(draw: &Draw<'_>, state: &State) -> String {
    let shape = match draw.shape {
        Shape::Primitive(primitive) => format!("{primitive:?}"),
        shape @ (Shape::Screen(_) | Shape::Surface(_)) => format!("{shape:?}"),
    };
    let ColorBuffer {
        address,
        stride,
        format,
    } = state.color_buffer();
    let mut parts = vec![
        format!("{shape} with {} vertices", draw.vertices.len()),
        format!("color buffer {address}, stride {stride}, {format:?}"),
    ];
    if let Some(clear) = state.clear() {
        parts.push(format!("{clear:?}"));
        return parts.join(", ");
    }
    if let Some(texture) = state.texture() {
        let level = state.texture_level(0);
        parts.push(format!(
            "texture {}, stride {}, {} x {}, format {}, effect {}",
            level.address, level.stride, level.width, level.height, texture.format, texture.effect
        ));
    }
    let mut add = |name: &str, part: Option<String>| {
        parts.extend(part.map(|part| format!("{name} {part}")));
    };
    add("blending", state.blend().map(|blend| format!("{blend:?}")));
    add(
        "alpha test",
        state.alpha_test().map(|test| format!("{test:?}")),
    );
    add(
        "color test",
        state.color_test().map(|test| format!("{test:?}")),
    );
    add(
        "stencil test",
        state.stencil_test().map(|test| format!("{test:?}")),
    );
    add(
        "depth test",
        state.depth_test().map(|test| format!("{test:?}")),
    );
    parts.join(", ")
}
