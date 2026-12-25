//! Finds the draws that change one pixel in one frame. See docs/design.md#draws-of-a-pixel

use crate::{
    draw_watch::{DrawWatch, Record},
    presses,
};
use psp_core::{
    address::PhysAddr,
    graphics_engine::{
        renderer::{Draw, Shape},
        state::{ColorBuffer, State},
    },
    memory::Memory,
};
use std::fmt;

/// The GE has 10 bits for a position on the screen.
const POSITIONS: u32 = 1024;

pub struct PixelWatch {
    x: u32,
    y: u32,
    /// One text for each change.
    changes: Record<Vec<String>>,
}

impl PixelWatch {
    pub fn new(x: &str, y: &str, frame: &str) -> Result<Self, String> {
        Ok(Self {
            x: position("X", x)?,
            y: position("Y", y)?,
            changes: Record::new(presses::frame("FRAME", frame)?),
        })
    }
}

impl DrawWatch for PixelWatch {
    fn start_frame(&self, frame: u64) {
        self.changes.start_frame(frame);
    }

    fn is_on(&self) -> bool {
        self.changes.is_on()
    }

    /// The bytes of the pixel. A buffer that does not have the pixel gives nothing.
    fn read(&self, state: &State, memory: &Memory) -> Option<Vec<u8>> {
        let buffer = state.color_buffer();
        if self.x >= buffer.stride {
            return None;
        }
        let size = buffer.format.size();
        let offset = (self.y * buffer.stride + self.x) * size as u32;
        let bytes = memory.slice(PhysAddr(buffer.address.0 + offset), size);
        bytes.ok().map(<[u8]>::to_vec)
    }

    fn add_draw(&self, draw: &Draw<'_>, state: &State, bytes: Option<[Vec<u8>; 2]>) {
        self.changes.add_draw(|draw_number, changes| {
            let Some([old, new]) = bytes.filter(|[old, new]| old != new) else {
                return;
            };
            let colors = format!("{} -> {}", number(&old), number(&new));
            let parts = describe(draw, state);
            changes.push(format!("draw {draw_number}: {colors}, {parts}"));
        });
    }
}

impl fmt::Display for PixelWatch {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { x, y, changes } = self;
        changes.look(|changes| {
            let mut changes = changes.iter();
            changes.try_for_each(|change| writeln!(text, "{change}"))
        })?;
        let name = format!("pixel ({x}, {y})");
        changes.write(text, &name, |text, draws, changes| {
            write!(text, "{} of {draws} draws changed it", changes.len())
        })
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
