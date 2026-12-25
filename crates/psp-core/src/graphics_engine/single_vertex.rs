//! Shapes from the commands `0xF0` to `0xF9`. Their vertices are not in the memory.
//! See docs/hardware/graphics-engine.md#single-vertex.

use super::{
    command::Command,
    open_shape::OpenShape,
    renderer::{Primitive, Vertex},
    state::State,
    unsupported,
};
use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

/// Smooth edges, and switches that no source explains.
const UNKNOWN_SWITCHES: u32 = 0x3_F800;

/// The shape that the next command `0xF7` can continue.
#[derive(Default)]
pub struct SingleShape {
    shape: OpenShape,
    /// The argument of the first command.
    switches: u32,
}

/// The vertices to draw, with the state that their switches give.
pub struct SingleDraw {
    pub primitive: Primitive,
    pub vertices: Vec<Vertex>,
    pub state: State,
}

impl SingleShape {
    pub fn set_new_state(&mut self) {
        self.shape.set_new_state();
    }

    pub fn add(&mut self, command: Command, state: &State) -> Result<SingleDraw, Fault> {
        let primitive = match Primitive::from_number(command.argument() >> 8 & 7) {
            Some(primitive) => {
                self.shape = OpenShape::start(primitive);
                self.switches = command.argument();
                primitive
            }
            None => self.shape.primitive(command)?,
        };
        if self.switches & UNKNOWN_SWITCHES != 0 {
            return Err(unsupported("the switches of a single vertex", command.0));
        }
        let state = state.with_switches(self.switches);
        examine_texture(&state)?;
        let vertices = self.shape.add(primitive, vec![state.single_vertex()]);
        Ok(SingleDraw {
            primitive,
            vertices,
            state,
        })
    }
}

/// The console pictures have only textures without through mode, and with a Q of 1.
fn examine_texture(state: &State) -> Result<(), Fault> {
    if state.texture().is_none() || state.clear().is_some() {
        return Ok(());
    }
    if state.vertex_type().is_through {
        let what = "a texture on a single vertex in through mode";
        return Err(unsupported(what, 1));
    }
    match state.single_vertex_q() {
        q if q == 1.0_f32.to_bits() => Ok(()),
        q => Err(unsupported("Q of a single vertex", q)),
    }
}

impl Value for SingleShape {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { shape, switches } = self;
        section.value(shape)?;
        section.value(switches)
    }
}
