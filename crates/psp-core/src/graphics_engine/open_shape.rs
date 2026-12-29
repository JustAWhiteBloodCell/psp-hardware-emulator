//! Primitive 7 adds vertices to the last shape.
//! See docs/hardware/graphics-engine.md#next-part-of-a-shape.

use super::{
    command::Command,
    renderer::{Primitive, Vertex},
    unsupported,
};
use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

/// The longest list is from a strip.
const MOST_VERTICES: usize = 3;
const NO_PRIMITIVE: u32 = 7;

/// The shape that the next draw command can continue.
#[derive(Default)]
pub struct OpenShape {
    primitive: Option<Primitive>,
    /// The vertices that the next part needs.
    vertices: Vec<Vertex>,
    /// The state is not that of the vertices.
    has_new_state: bool,
}

impl OpenShape {
    pub fn start(primitive: Primitive) -> Self {
        Self {
            primitive: Some(primitive),
            ..Self::default()
        }
    }

    pub fn set_new_state(&mut self) {
        self.has_new_state = true;
    }

    pub fn primitive(&self, command: Command) -> Result<Primitive, Fault> {
        if self.has_new_state && !self.vertices.is_empty() {
            let what = "a different state in an incomplete shape";
            return Err(unsupported(what, command.0));
        }
        let what = "the next part of a shape that did not start";
        self.primitive.ok_or_else(|| unsupported(what, command.0))
    }

    /// Returns the vertices to draw. Most draws start a shape, so they need no copy.
    pub fn add(&mut self, primitive: Primitive, vertices: Vec<Vertex>) -> Vec<Vertex> {
        let mut all = std::mem::take(&mut self.vertices);
        if all.is_empty() {
            all = vertices;
        } else {
            all.extend(vertices);
        }
        self.vertices = rest(primitive, &all);
        self.has_new_state = false;
        all
    }
}

/// The vertices that the next part uses again.
fn rest(primitive: Primitive, all: &[Vertex]) -> Vec<Vertex> {
    let last = |count: usize| all[all.len() - count..].to_vec();
    match (primitive, all) {
        (Primitive::Points, _) => Vec::new(),
        (Primitive::Lines | Primitive::Rectangles, _) => last(all.len() % 2),
        (Primitive::Triangles, _) => last(all.len() % 3),
        (Primitive::LineStrip, _) => last(all.len().min(1)),
        (Primitive::TriangleFan, &[center, .., end]) => vec![center, end],
        // The first triangle has no pixels, and the next one has the direction of a second triangle.
        (Primitive::TriangleStrip, &[.., first, second]) if all.len() % 2 == 1 => {
            vec![first, first, second]
        }
        (Primitive::TriangleStrip | Primitive::TriangleFan, _) => last(all.len().min(2)),
    }
}

impl Value for OpenShape {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            primitive,
            vertices,
            has_new_state,
        } = self;
        let mut number = primitive.map_or(NO_PRIMITIVE, |primitive| primitive as u32);
        section.value(&mut number)?;
        section.check(number <= NO_PRIMITIVE, "the primitive")?;
        *primitive = Primitive::from_number(number);
        section.list(vertices, MOST_VERTICES)?;
        section.value(has_new_state)
    }
}

impl Value for Vertex {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            position,
            normal,
            texture,
            color,
            weights,
            effects,
        } = self;
        for number in position
            .iter_mut()
            .chain(normal)
            .chain(texture)
            .chain(weights)
        {
            let mut bits = number.to_bits();
            section.value(&mut bits)?;
            *number = f32::from_bits(bits);
        }
        section.value(color)?;
        section.value(&mut effects.second_color)?;
        section.value(&mut effects.fog)
    }
}
