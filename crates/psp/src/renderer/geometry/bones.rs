//! The bones of a draw, for the shader `bones.comp`.

use super::{bytes::add_numbers, matrix::Matrix, model::columns};
use psp_core::graphics_engine::{renderer::Vertex, state::State};

const MOST_BONES: usize = 8;

/// The block in the shader has the same sequence. The last three numbers are 0 until the renderer
/// knows the place of the vertices in the buffers.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Bones {
    matrices: [Matrix; MOST_BONES],
    count: u32,
    first_point: u32,
    first_weight: u32,
    point_count: u32,
}

impl Bones {
    /// Returns nothing if the vertices have no weights.
    pub fn new(state: &State) -> Option<Self> {
        let kind = state.vertex_type();
        (kind.weight != 0).then(|| Self {
            matrices: std::array::from_fn(|index| columns(&state.bone_matrix(index))),
            count: kind.weight_count,
            first_point: 0,
            first_weight: 0,
            point_count: 0,
        })
    }

    /// The place of the vertices in the buffers.
    pub fn at(self, first_point: u32, first_weight: u32, point_count: u32) -> Self {
        Self {
            first_point,
            first_weight,
            point_count,
            ..self
        }
    }
}

pub fn write_weights(vertex: &Vertex, bytes: &mut Vec<u8>) {
    add_numbers(bytes, vertex.weights);
}

#[cfg(test)]
mod tests {
    use super::{super::bytes::tests::numbers, *};

    #[test]
    fn each_vertex_has_eight_weights() {
        let weights = [1.0, 0.5, 0.25, 2.0, 0.0, -1.0, 4.0, 8.0];
        let vertex = Vertex {
            weights,
            ..Vertex::default()
        };
        let mut bytes = Vec::new();
        write_weights(&vertex, &mut bytes);
        assert_eq!(numbers(&bytes), weights);
    }
}
