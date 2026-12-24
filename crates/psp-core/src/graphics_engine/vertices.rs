//! Decodes the vertices of a draw command. See docs/hardware/graphics-engine.md#vertex-type.

use super::{command, renderer::Vertex, state::State, unsupported};
use crate::{
    address::PhysAddr,
    fault::Fault,
    memory::{Memory, check_alignment},
};

/// Through mode with a position of 16 bits, and no other parts.
const THROUGH_16_BIT_POSITION: u32 = 0x80_0100;
const VERTEX_SIZE: u32 = 6;

/// Returns the vertices and the address after them.
pub fn decode(
    state: &State,
    address: u32,
    count: u32,
    memory: &Memory,
) -> Result<(Vec<Vertex>, u32), Fault> {
    let vertex_type = state.bits(command::VERTEX_TYPE, 0, 24);
    if vertex_type != THROUGH_16_BIT_POSITION {
        return Err(unsupported("the vertex type", vertex_type));
    }
    // The count has 16 bits, so the size cannot be too large.
    let size = count * VERTEX_SIZE;
    check_alignment(PhysAddr(address), 2)?;
    let bytes = memory.slice(PhysAddr(address), size as usize)?;
    let (vertices, _) = bytes.as_chunks();
    let vertices = vertices.iter().copied().map(through_16_bit).collect();
    Ok((vertices, address.wrapping_add(size)))
}

/// X and Y have a sign, but the depth does not.
fn through_16_bit([x0, x1, y0, y1, z0, z1]: [u8; VERTEX_SIZE as usize]) -> Vertex {
    Vertex {
        position: [
            i16::from_le_bytes([x0, x1]).into(),
            i16::from_le_bytes([y0, y1]).into(),
            u16::from_le_bytes([z0, z1]).into(),
        ],
        texture: [0.0; 2],
        color: [0; 4],
    }
}
