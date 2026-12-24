//! Vertices, matrices and the parts of the screen.

use super::State;

/// The numbers are in docs/hardware/graphics-engine.md#vertex-type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexType {
    pub texture: u32,
    pub color: u32,
    pub normal: u32,
    pub position: u32,
    pub weight: u32,
    pub index: u32,
    pub weight_count: u32,
    pub morph_count: u32,
    /// The coordinates are screen coordinates, so there is no transformation.
    pub is_through: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub scale: [f32; 3],
    pub center: [f32; 3],
}

/// The end is the last pixel in the area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub start: (u32, u32),
    pub end: (u32, u32),
}

/// How the GE divides a curved surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patch {
    pub divisions: (u32, u32),
    pub primitive: u32,
    pub front_face: u32,
    pub is_culled: bool,
}

impl State {
    pub fn vertex_type(&self) -> VertexType {
        todo!()
    }

    pub fn morph_weights(&self) -> [f32; 8] {
        todo!()
    }

    /// The index is 0 to 7.
    pub fn bone_matrix(&self, _index: usize) -> [f32; 12] {
        todo!()
    }

    pub fn world_matrix(&self) -> [f32; 12] {
        todo!()
    }

    pub fn view_matrix(&self) -> [f32; 12] {
        todo!()
    }

    pub fn projection_matrix(&self) -> [f32; 16] {
        todo!()
    }

    pub fn texture_matrix(&self) -> [f32; 12] {
        todo!()
    }

    pub fn viewport(&self) -> Viewport {
        todo!()
    }

    /// The GE subtracts this offset from the coordinates.
    pub fn screen_offset(&self) -> (f32, f32) {
        todo!()
    }

    pub fn region(&self) -> Area {
        todo!()
    }

    pub fn scissor(&self) -> Area {
        todo!()
    }

    pub fn depth_range(&self) -> (u32, u32) {
        todo!()
    }

    pub fn is_depth_clamped(&self) -> bool {
        todo!()
    }

    /// The culling order, or nothing if the GE draws both sides.
    pub fn culling(&self) -> Option<u32> {
        todo!()
    }

    pub fn has_smooth_shading(&self) -> bool {
        todo!()
    }

    pub fn has_reversed_normals(&self) -> bool {
        todo!()
    }

    pub fn patch(&self) -> Patch {
        todo!()
    }
}
