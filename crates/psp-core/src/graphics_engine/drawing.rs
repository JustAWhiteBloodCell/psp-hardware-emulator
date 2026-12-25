//! Gives the draw commands to the renderer. See docs/hardware/graphics-engine.md#renderer.

use super::{
    DEVICE,
    changes::Changes,
    command::{self, Command},
    open_shape::OpenShape,
    renderer::{Draw, Primitive, Renderer, Shape, Surface, SurfaceKind},
    state::{State, palette_load_size},
    unsupported,
    vertices::Addresses,
};
use crate::{
    fault::Fault,
    memory::Memory,
    saved_state::{Section, StateError, Value},
    warning::{Warning, Warnings},
};

/// A surface needs this number of control points in each direction.
const PATCH_POINTS: u32 = 4;
/// The texture modes and the input of the texture matrix that need coordinates.
/// See docs/hardware/graphics-engine.md#texture-coordinates
const MATRIX_MODE: u32 = 1;
const ENVIRONMENT_MODE: u32 = 2;
const COORDINATE_INPUT: u32 = 1;

/// One draw command.
struct Work {
    command: Command,
    /// The number of vertices.
    count: u32,
    shape: Shape,
}

pub struct Drawing {
    renderer: Option<Box<dyn Renderer>>,
    /// The renderer has pixels that the memory does not have.
    changes: Changes,
    open_shape: OpenShape,
    warnings: Warnings,
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            renderer: None,
            changes: Changes::default(),
            open_shape: OpenShape::default(),
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl Drawing {
    pub fn new(renderer: Box<dyn Renderer>) -> Self {
        Self {
            renderer: Some(renderer),
            ..Self::default()
        }
    }

    pub fn lose_power(&mut self) {
        *self = Self {
            renderer: self.renderer.take(),
            ..Self::default()
        };
    }

    pub fn warnings(&self) -> &[Warning] {
        self.warnings.list()
    }

    pub fn draw(
        &mut self,
        command: Command,
        addresses: &mut Addresses,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        let primitive = match Primitive::from_number(command.argument() >> 16 & 7) {
            Some(primitive) => {
                self.open_shape = OpenShape::start(primitive);
                primitive
            }
            None => self.open_shape.primitive(command)?,
        };
        let work = Work {
            command,
            count: command.count(),
            shape: Shape::Primitive(primitive),
        };
        self.draw_shape(&work, addresses, state, memory)
    }

    /// Draws nothing if there are not sufficient control points for one patch.
    pub fn draw_surface(
        &mut self,
        command: Command,
        addresses: &mut Addresses,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        self.end_shape();
        let surface = surface(command);
        let (u, v) = surface.points;
        if u < PATCH_POINTS || v < PATCH_POINTS {
            return Ok(());
        }
        let work = Work {
            command,
            count: u * v,
            shape: Shape::Surface(surface),
        };
        self.draw_shape(&work, addresses, state, memory)
    }

    fn draw_shape(
        &mut self,
        work: &Work,
        addresses: &mut Addresses,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        if self.changes.are_in_texture(state) {
            self.write_back(memory)?;
        }
        let renderer = self
            .renderer
            .as_mut()
            .ok_or_else(|| unsupported("the draw command", work.command.0))?;
        let shape = work.shape;
        if matches!(shape, Shape::Primitive(_)) && lacks_coordinates(state) {
            let bits = state.bits(command::VERTEX_TYPE, 0, 24);
            return Err(unsupported("a texture without coordinates in type", bits));
        }
        let mut vertices = addresses.read(work.count, state, memory)?;
        if let Shape::Primitive(primitive) = shape {
            vertices = self.open_shape.add(primitive, vertices);
        }
        let draw = Draw {
            shape,
            vertices: &vertices,
        };
        self.changes.add_draw(state);
        renderer.draw(&draw, state, memory)
    }

    /// The next command cannot continue the shape.
    pub fn end_shape(&mut self) {
        self.open_shape = OpenShape::default();
    }

    /// Call this if a command changes the state.
    pub fn set_new_state(&mut self) {
        self.open_shape.set_new_state();
    }

    /// A list that sets all commands to 0 draws a point by accident. This does not draw it.
    /// See docs/hardware/graphics-engine.md#single-vertex
    pub fn draw_single_vertex(&mut self, command: Command, state: &State) -> Result<(), Fault> {
        if !state.has_empty_single_vertex() {
            return Err(unsupported("the draw command", command.0));
        }
        self.warnings
            .add("did not draw the single vertex", command.0);
        Ok(())
    }

    /// The palette can be in a buffer that the renderer changed.
    pub fn load_palette(
        &mut self,
        blocks: u32,
        state: &mut State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        let size = palette_load_size(blocks);
        if self.changes.are_in_palette(state, size) {
            self.write_back(memory)?;
        }
        state.load_palette(size, memory)
    }

    /// After this, the memory has all pixels.
    pub fn write_back(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        match &mut self.renderer {
            Some(renderer) if self.changes.take() => renderer.write_back(memory),
            _ => Ok(()),
        }
    }
}

fn surface(command: Command) -> Surface {
    let bits = |first: u32, count: u32| command.argument() >> first & ((1 << count) - 1);
    let kind = if command.number() == command::DRAW_SPLINE {
        SurfaceKind::Spline {
            edges: (bits(16, 2), bits(18, 2)),
        }
    } else {
        SurfaceKind::Bezier
    };
    Surface {
        kind,
        points: (bits(0, 8), bits(8, 8)),
    }
}

/// The texture needs coordinates, but the vertices do not have them.
fn lacks_coordinates(state: &State) -> bool {
    let kind = state.vertex_type();
    if kind.texture != 0 || state.texture().is_none() || state.clear().is_some() {
        return false;
    }
    let mapping = state.texture_mapping();
    kind.is_through
        || match mapping.mode {
            MATRIX_MODE => mapping.projection == COORDINATE_INPUT,
            mode => mode != ENVIRONMENT_MODE,
        }
}

impl Value for Drawing {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            // It has nothing that the memory does not have.
            renderer: _,
            changes,
            open_shape,
            warnings,
        } = self;
        section.check(changes.is_empty(), "pixels that are not in the memory")?;
        section.value(open_shape)?;
        section.value(warnings)
    }
}
