//! Decodes the vertices of a draw command. See docs/hardware/graphics-engine.md#vertex-type.

use super::{command, renderer::Vertex, state::State, unsupported, vertex_layout::Layout};
use crate::{
    address::PhysAddr,
    fault::Fault,
    memory::{Memory, check_alignment},
    saved_state::{Section, StateError, Value},
};
use std::ops::Range;

const INDEX_8: u32 = 1;
const INDEX_16: u32 = 2;
const INDEX_32: u32 = 3;
/// The GE uses only the low 16 bits of an index.
const INDEX_LIMIT: u64 = 1 << 16;

/// Where the next draw command reads. The registers show these addresses.
#[derive(Default)]
pub struct Addresses {
    pub vertices: u32,
    pub indices: u32,
}

impl Addresses {
    /// The memory that `read` needs, or more. An index can select each of the 65,536 vertices.
    pub fn areas(&self, count: u32, state: &State) -> Result<[Range<u64>; 2], Fault> {
        let size = u64::from(Layout::new(state)?.size);
        let area = |start: u32, size: u64| u64::from(start)..u64::from(start) + size;
        let index_size = match state.vertex_type().index {
            0 => return Ok([area(self.vertices, u64::from(count) * size), 0..0]),
            INDEX_8 => 1,
            INDEX_16 => 2,
            _ => 4,
        };
        let vertices = area(self.vertices, INDEX_LIMIT * size);
        Ok([vertices, area(self.indices, u64::from(count) * index_size)])
    }

    /// Reads the vertices, and moves the address of the vertices or of the indices after them.
    pub fn read(
        &mut self,
        count: u32,
        state: &State,
        memory: &Memory,
    ) -> Result<Vec<Vertex>, Fault> {
        let layout = Layout::new(state)?;
        check_alignment(PhysAddr(self.vertices), layout.alignment as usize)?;
        let vertex = |index: u32| {
            let at = self.vertices.wrapping_add(index * layout.size);
            let bytes = memory.slice(PhysAddr(at), layout.size as usize)?;
            Ok(layout.decode(bytes))
        };
        // An index and the count have 16 bits or less, so no size is too large.
        let index_size = match state.vertex_type().index {
            0 => {
                let vertices = (0..count).map(vertex).collect::<Result<_, _>>()?;
                self.vertices = self.vertices.wrapping_add(count * layout.size);
                return Ok(vertices);
            }
            INDEX_8 => 1,
            INDEX_16 => 2,
            INDEX_32 => 4,
            _ => return Err(unknown_type(state)),
        };
        let indices = read_indices(self.indices, count, index_size, memory)?;
        let vertices = indices.map(vertex).collect::<Result<_, _>>()?;
        self.indices = self.indices.wrapping_add(count * index_size);
        Ok(vertices)
    }
}

fn read_indices(
    address: u32,
    count: u32,
    size: u32,
    memory: &Memory,
) -> Result<impl Iterator<Item = u32>, Fault> {
    check_alignment(PhysAddr(address), size as usize)?;
    let bytes = memory.slice(PhysAddr(address), (count * size) as usize)?;
    let index = |bytes: &[u8]| {
        let digits = bytes.iter().rev();
        digits.fold(0, |value, &byte| value << 8 | u32::from(byte)) & 0xFFFF
    };
    Ok(bytes.chunks_exact(size as usize).map(index))
}

pub fn unknown_type(state: &State) -> Fault {
    unsupported("the vertex type", state.bits(command::VERTEX_TYPE, 0, 24))
}

impl Value for Addresses {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { vertices, indices } = self;
        section.value(vertices)?;
        section.value(indices)
    }
}
