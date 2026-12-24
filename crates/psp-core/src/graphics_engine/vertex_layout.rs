//! The location of the parts in a vertex. See docs/hardware/graphics-engine.md#vertex-type.

use super::{
    command,
    renderer::Vertex,
    state::{State, VertexType},
    unsupported,
    vertices::unknown_type,
};
use crate::{fault::Fault, screen::PixelFormat};

/// These bits of the vertex type have no known function.
const UNKNOWN_BITS: u32 = 0x62_2000;
const LARGEST_DEPTH: f32 = 65535.0;

/// The number of bits in a texture coordinate or in a part of a position.
#[derive(Clone, Copy)]
enum Number {
    Bits16,
    Float,
}

impl Number {
    fn new(number: u32) -> Option<Self> {
        match number {
            2 => Some(Self::Bits16),
            3 => Some(Self::Float),
            _ => None,
        }
    }

    fn size(self) -> u32 {
        match self {
            Self::Bits16 => 2,
            Self::Float => 4,
        }
    }
}

/// A part with the offset of its first byte.
type Part<T> = (T, usize);

pub struct Layout {
    texture: Option<Part<Number>>,
    color: Option<Part<PixelFormat>>,
    /// `None` for a position of 8 bits, which is 0 in through mode.
    position: Part<Option<Number>>,
    /// The color of a vertex that has no color.
    material: [u8; 4],
    pub size: u32,
    pub alignment: u32,
}

impl Layout {
    /// Knows only through mode. A type with unknown parts is a fault.
    pub fn new(state: &State) -> Result<Self, Fault> {
        let kind = state.vertex_type();
        let bits = state.bits(command::VERTEX_TYPE, 0, 24);
        let (texture, color, position) = known_parts(kind)
            .filter(|_| bits & UNKNOWN_BITS == 0)
            .ok_or_else(|| unknown_type(state))?;
        if texture.is_none() && state.texture().is_some() && state.clear().is_none() {
            return Err(unsupported("a texture without coordinates in type", bits));
        }
        let mut end = End {
            offset: 0,
            alignment: 1,
        };
        Ok(Self {
            texture: texture.map(|number| (number, end.add(number.size(), 2))),
            color: color.map(|format| (format, end.add(format.size() as u32, 1))),
            position: (position, end.add(position.map_or(1, Number::size), 3)),
            material: state.material().ambient.to_le_bytes(),
            size: end.offset.next_multiple_of(end.alignment),
            alignment: end.alignment,
        })
    }

    /// The bytes have the size of the layout.
    pub fn decode(&self, bytes: &[u8]) -> Vertex {
        let (number, offset) = self.position;
        Vertex {
            position: number.map_or([0.0; 3], |number| position(&bytes[offset..], number)),
            texture: self.texture.map_or([0.0; 2], |(number, offset)| {
                let read = match number {
                    Number::Bits16 => unsigned,
                    Number::Float => float,
                };
                [0, 1].map(|index| read(&bytes[offset..], index))
            }),
            color: self.color.map_or(self.material, |(format, offset)| {
                format.rgba(&bytes[offset..])
            }),
            ..Vertex::default()
        }
    }
}

/// The parts are in this sequence: texture coordinates, color and position.
fn known_parts(kind: VertexType) -> Option<(Option<Number>, Option<PixelFormat>, Option<Number>)> {
    if !kind.is_through || (kind.normal, kind.weight, kind.morph_count) != (0, 0, 1) {
        return None;
    }
    let texture = match kind.texture {
        0 => None,
        number => Some(Number::new(number)?),
    };
    let color = match kind.color {
        0 => None,
        number => Some(color_format(number)?),
    };
    let position = match kind.position {
        1 => None,
        number => Some(Number::new(number)?),
    };
    Some((texture, color, position))
}

fn color_format(number: u32) -> Option<PixelFormat> {
    match number {
        4 => Some(PixelFormat::Rgb565),
        5 => Some(PixelFormat::Rgba5551),
        6 => Some(PixelFormat::Rgba4444),
        7 => Some(PixelFormat::Rgba8888),
        _ => None,
    }
}

/// The end of the parts until now, and their largest alignment.
struct End {
    offset: u32,
    alignment: u32,
}

impl End {
    /// Each part starts at a multiple of the size of its elements. Returns its offset.
    fn add(&mut self, element: u32, count: u32) -> usize {
        let start = self.offset.next_multiple_of(element);
        self.offset = start + element * count;
        self.alignment = self.alignment.max(element);
        start as usize
    }
}

fn position(bytes: &[u8], number: Number) -> [f32; 3] {
    let [x, y, depth] = match number {
        Number::Bits16 => [signed(bytes, 0), signed(bytes, 1), unsigned(bytes, 2)],
        Number::Float => [0, 1, 2].map(|index| float(bytes, index)),
    };
    [x, y, depth.clamp(0.0, LARGEST_DEPTH)]
}

fn element<const N: usize>(bytes: &[u8], index: usize) -> [u8; N] {
    std::array::from_fn(|byte| bytes[index * N + byte])
}

fn signed(bytes: &[u8], index: usize) -> f32 {
    i16::from_le_bytes(element(bytes, index)).into()
}

fn unsigned(bytes: &[u8], index: usize) -> f32 {
    u16::from_le_bytes(element(bytes, index)).into()
}

fn float(bytes: &[u8], index: usize) -> f32 {
    f32::from_le_bytes(element(bytes, index))
}
