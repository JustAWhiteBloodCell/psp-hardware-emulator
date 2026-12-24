//! Vertices, matrices and the parts of the screen.

use super::{BONE, PROJECTION, State, TEXTURE, VIEW, WORLD};
use crate::graphics_engine::command;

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
        let bits = |first, count| self.bits(command::VERTEX_TYPE, first, count);
        VertexType {
            texture: bits(0, 2),
            color: bits(2, 3),
            normal: bits(5, 2),
            position: bits(7, 2),
            weight: bits(9, 2),
            index: bits(11, 2),
            weight_count: bits(14, 3) + 1,
            morph_count: bits(18, 3) + 1,
            is_through: bits(23, 1) != 0,
        }
    }

    pub fn morph_weights(&self) -> [f32; 8] {
        self.floats(command::MORPH_WEIGHT)
    }

    /// The index is 0 to 7.
    pub fn bone_matrix(&self, index: usize) -> [f32; 12] {
        self.matrix(BONE.first + index * 12)
    }

    pub fn world_matrix(&self) -> [f32; 12] {
        self.matrix(WORLD.first)
    }

    pub fn view_matrix(&self) -> [f32; 12] {
        self.matrix(VIEW.first)
    }

    pub fn projection_matrix(&self) -> [f32; 16] {
        self.matrix(PROJECTION.first)
    }

    pub fn texture_matrix(&self) -> [f32; 12] {
        self.matrix(TEXTURE.first)
    }

    pub fn viewport(&self) -> Viewport {
        Viewport {
            scale: self.floats(command::VIEWPORT_SCALE),
            center: self.floats(command::VIEWPORT_CENTER),
        }
    }

    /// The GE subtracts this offset from the coordinates.
    pub fn screen_offset(&self) -> (f32, f32) {
        let pixels = |number| f32::from(self.argument(number) as u16) / 16.0;
        (
            pixels(command::SCREEN_OFFSET),
            pixels(command::SCREEN_OFFSET + 1),
        )
    }

    pub fn region(&self) -> Area {
        Area {
            start: self.pair(command::REGION_START),
            end: self.pair(command::REGION_END),
        }
    }

    pub fn scissor(&self) -> Area {
        Area {
            start: self.pair(command::SCISSOR_START),
            end: self.pair(command::SCISSOR_END),
        }
    }

    pub fn depth_range(&self) -> (u32, u32) {
        (
            self.bits(command::DEPTH_MINIMUM, 0, 16),
            self.bits(command::DEPTH_MAXIMUM, 0, 16),
        )
    }

    pub fn is_depth_clamped(&self) -> bool {
        self.flag(command::DEPTH_CLAMP_ON)
    }

    /// The culling order, or nothing if the GE draws both sides.
    pub fn culling(&self) -> Option<u32> {
        self.flag(command::CULLING_ON)
            .then(|| self.bits(command::CULLING_ORDER, 0, 1))
    }

    pub fn has_smooth_shading(&self) -> bool {
        self.flag(command::SMOOTH_SHADING)
    }

    pub fn has_reversed_normals(&self) -> bool {
        self.flag(command::REVERSED_NORMALS)
    }

    /// All parts of the single vertex are 0.
    pub fn has_empty_single_vertex(&self) -> bool {
        (command::VERTEX_X..=command::VERTEX_SECOND_COLOR).all(|number| self.argument(number) == 0)
    }

    pub fn patch(&self) -> Patch {
        let divisions = |first| self.bits(command::PATCH_DIVISIONS, first, 7);
        Patch {
            divisions: (divisions(0), divisions(8)),
            primitive: self.bits(command::PATCH_PRIMITIVE, 0, 2),
            front_face: self.bits(command::PATCH_FRONT_FACE, 0, 1),
            is_culled: self.flag(command::PATCH_CULLING_ON),
        }
    }
}
