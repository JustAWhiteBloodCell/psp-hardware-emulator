//! The location of the parts in a vertex. See docs/hardware/graphics-engine.md#vertex-type.

use super::{
    command, morph,
    renderer::{Effects, Vertex},
    state::{State, VertexType},
    vertex_number::Number,
    vertices::unknown_type,
};
use crate::{fault::Fault, screen::PixelFormat};

/// These bits of the vertex type have no known function.
const UNKNOWN_BITS: u32 = 0x62_2000;
const LARGEST_DEPTH: f32 = 65535.0;

/// A part with the offset of its first byte.
type Part<T> = (T, usize);

pub struct Layout {
    weights: Option<Part<Number>>,
    weight_count: usize,
    texture: Option<Part<Number>>,
    color: Option<Part<PixelFormat>>,
    normal: Option<Part<Number>>,
    position: Part<Number>,
    is_through: bool,
    /// The color of a vertex that has no color.
    material: [u8; 4],
    morph_weights: [f32; 8],
    morph_count: usize,
    /// The size of one morph vertex.
    morph_size: usize,
    /// The size of all morph vertices of one vertex.
    pub size: u32,
    pub alignment: u32,
}

impl Layout {
    /// A type with unknown parts is a fault.
    pub fn new(state: &State) -> Result<Self, Fault> {
        let kind = state.vertex_type();
        let bits = state.bits(command::VERTEX_TYPE, 0, 24);
        let (color, position) = known_parts(kind)
            .filter(|_| bits & UNKNOWN_BITS == 0)
            .ok_or_else(|| unknown_type(state))?;
        let mut end = End {
            offset: 0,
            alignment: 1,
        };
        let mut numbers = |number, count| {
            let number = Number::new(number)?;
            Some((number, end.add(number.size(), count)))
        };
        let weights = numbers(kind.weight, kind.weight_count);
        let texture = numbers(kind.texture, 2);
        let color = color.map(|format| (format, end.add(format.size() as u32, 1)));
        let normal = Number::new(kind.normal).map(|number| (number, end.add(number.size(), 3)));
        let position = (position, end.add(position.size(), 3));
        let morph_size = end.offset.next_multiple_of(end.alignment);
        Ok(Self {
            weights,
            weight_count: kind.weight_count as usize,
            texture,
            color,
            normal,
            position,
            is_through: kind.is_through,
            material: state.material().ambient.to_le_bytes(),
            morph_weights: state.morph_weights(),
            morph_count: kind.morph_count as usize,
            morph_size: morph_size as usize,
            size: morph_size * kind.morph_count,
            alignment: end.alignment,
        })
    }

    /// The bytes have the size of the layout.
    pub fn decode(&self, bytes: &[u8]) -> Vertex {
        if self.morph_count == 1 {
            return self.decode_one(bytes);
        }
        let parts = bytes.chunks_exact(self.morph_size);
        let vertices: Vec<Vertex> = parts.map(|bytes| self.decode_one(bytes)).collect();
        let mut vertex = morph::mix(&vertices, &self.morph_weights);
        match self.color {
            Some((PixelFormat::Rgb565, _)) => vertex.color[3] = 255,
            Some(_) => {}
            None => vertex.color = self.material,
        }
        vertex
    }

    fn decode_one(&self, bytes: &[u8]) -> Vertex {
        Vertex {
            position: self.position(bytes),
            normal: self.normal.map_or([0.0; 3], |part| signed(bytes, part)),
            texture: self.texture.map_or([0.0; 2], |(number, offset)| {
                let scale = if self.is_through { 1.0 } else { number.scale() };
                [0, 1].map(|index| number.unsigned(&bytes[offset..], index) * scale)
            }),
            color: self.color.map_or(self.material, |(format, offset)| {
                format.rgba(&bytes[offset..])
            }),
            weights: self.weights(bytes),
            effects: Effects::NONE,
        }
    }

    fn position(&self, bytes: &[u8]) -> [f32; 3] {
        let (number, offset) = self.position;
        if !self.is_through {
            return signed(bytes, self.position);
        }
        if number == Number::Bits8 {
            return [0.0; 3];
        }
        let bytes = &bytes[offset..];
        let depth = number.unsigned(bytes, 2).clamp(0.0, LARGEST_DEPTH);
        [number.signed(bytes, 0), number.signed(bytes, 1), depth]
    }

    fn weights(&self, bytes: &[u8]) -> [f32; 8] {
        let mut weights = [0.0; 8];
        if let Some((number, offset)) = self.weights {
            for (index, weight) in weights[..self.weight_count].iter_mut().enumerate() {
                *weight = number.unsigned(&bytes[offset..], index) * number.scale();
            }
        }
        weights
    }
}

/// Three numbers in model coordinates.
fn signed(bytes: &[u8], (number, offset): Part<Number>) -> [f32; 3] {
    [0, 1, 2].map(|index| number.signed(&bytes[offset..], index) * number.scale())
}

/// The formats that can be unknown: the color and the position.
fn known_parts(kind: VertexType) -> Option<(Option<PixelFormat>, Number)> {
    let has_model_parts = (kind.normal, kind.weight, kind.morph_count) != (0, 0, 1);
    if kind.is_through && (has_model_parts || kind.texture == 1) {
        return None;
    }
    let color = match kind.color {
        0 => None,
        number => Some(color_format(number)?),
    };
    Some((color, Number::new(kind.position)?))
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
