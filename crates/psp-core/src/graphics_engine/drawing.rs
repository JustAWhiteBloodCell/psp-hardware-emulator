//! Gives the draw commands to the renderer. See docs/hardware/graphics-engine.md#renderer.

use super::{
    DEVICE,
    command::{self, Command},
    open_shape::OpenShape,
    pixels::Pixels,
    renderer::{Draw, Primitive, Renderer, Shape, Surface, SurfaceKind},
    single_vertex::{SingleDraw, SingleShape},
    state::{State, palette_load_size},
    texture_memory, unsupported,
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
    pub pixels: Pixels,
    open_shape: OpenShape,
    single_shape: SingleShape,
    warnings: Warnings,
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            pixels: Pixels::default(),
            open_shape: OpenShape::default(),
            single_shape: SingleShape::default(),
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl Drawing {
    pub fn new(renderer: Box<dyn Renderer>) -> Self {
        Self {
            pixels: Pixels::new(renderer),
            ..Self::default()
        }
    }

    pub fn lose_power(&mut self) {
        *self = Self {
            pixels: std::mem::take(&mut self.pixels),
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
        self.pixels.check_renderer(work.command)?;
        self.single_shape.set_new_state();
        let shape = work.shape;
        if matches!(shape, Shape::Primitive(_)) && lacks_coordinates(state) {
            let bits = state.bits(command::VERTEX_TYPE, 0, 24);
            return Err(unsupported("a texture without coordinates in type", bits));
        }
        for area in addresses.areas(work.count, state)? {
            self.pixels.show(&area, memory)?;
        }
        let mut vertices = addresses.read(work.count, state, memory)?;
        if let Shape::Primitive(primitive) = shape {
            vertices = self.open_shape.add(primitive, vertices);
        }
        let draw = Draw {
            shape,
            vertices: &vertices,
        };
        self.send(work.command, &draw, state, memory)
    }

    /// Gives the shape to the renderer.
    fn send(
        &mut self,
        command: Command,
        draw: &Draw<'_>,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        for at in texture_memory::levels_without_memory(state, memory) {
            self.warnings
                .add("used texels of 0 without memory at", at.0);
        }
        self.pixels.draw(command, draw, state, memory)
    }

    /// The next command cannot continue the shape.
    pub fn end_shape(&mut self) {
        self.open_shape = OpenShape::default();
        self.single_shape = SingleShape::default();
    }

    /// Call this if a command changes the state.
    pub fn set_new_state(&mut self) {
        self.open_shape.set_new_state();
        self.single_shape.set_new_state();
    }

    /// A list that sets all commands to 0 draws a point by accident. This does not draw it.
    /// See docs/hardware/graphics-engine.md#single-vertex
    pub fn draw_single_vertex(
        &mut self,
        command: Command,
        state: &State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        self.open_shape.set_new_state();
        if state.has_empty_single_vertex() {
            self.single_shape = SingleShape::default();
            self.warnings
                .add("did not draw the single vertex", command.0);
            return Ok(());
        }
        self.pixels.check_renderer(command)?;
        let SingleDraw {
            primitive,
            vertices,
            state,
        } = self.single_shape.add(command, state)?;
        let draw = Draw {
            shape: Shape::Screen(primitive),
            vertices: &vertices,
        };
        self.send(command, &draw, &state, memory)
    }

    /// The palette can be in a buffer that the renderer changed.
    pub fn load_palette(
        &mut self,
        blocks: u32,
        state: &mut State,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        let size = palette_load_size(blocks);
        let start = u64::from(state.palette().address.0);
        self.pixels.show(&(start..start + size as u64), memory)?;
        state.load_palette(size, memory)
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
            pixels,
            open_shape,
            single_shape,
            warnings,
        } = self;
        section.check(pixels.is_in_memory(), "pixels that are not in the memory")?;
        section.value(open_shape)?;
        section.value(single_shape)?;
        section.value(warnings)
    }
}
