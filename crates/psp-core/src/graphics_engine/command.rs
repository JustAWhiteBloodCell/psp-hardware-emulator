//! The numbers of the commands. See docs/hardware/graphics-engine.md#commands.

/// One word of a list. The number is in the highest 8 bits.
#[derive(Clone, Copy)]
pub struct Command(pub u32);

impl Command {
    pub fn number(self) -> u8 {
        (self.0 >> 24) as u8
    }

    pub fn argument(self) -> u32 {
        self.0 & 0x00FF_FFFF
    }

    /// The number of items to draw, test or load. Its size depends on the command.
    pub fn count(self) -> u32 {
        let bits = if self.number() == LOAD_PALETTE { 6 } else { 16 };
        self.argument() & ((1 << bits) - 1)
    }

    /// Commands that change only the state.
    pub fn is_state(self) -> bool {
        matches!(
            self.number(),
            0x12 | 0x15..=0x28 | 0x2C..=0x33 | 0x36..=0x38 | 0x42..=0x4D | 0x50 | 0x51
                | 0x53..=0x58 | 0x5B..=0xB5 | 0xB8..=0xC3 | 0xC5..=0xD0 | 0xD2..=0xE9
                | 0xEB | 0xEC | 0xEE | 0xF0..=0xF6 | 0xF8 | 0xF9
        )
    }

    /// Not a state, but the data of the next command `0xF7`.
    pub fn is_part_of_single_vertex(self) -> bool {
        matches!(self.number(), 0xF0..=0xF6 | 0xF8 | 0xF9)
    }
}

pub const NOP: u8 = 0x00;
pub const VERTEX_ADDRESS: u8 = 0x01;
pub const INDEX_ADDRESS: u8 = 0x02;
pub const DRAW_PRIMITIVE: u8 = 0x04;
pub const DRAW_BEZIER: u8 = 0x05;
pub const DRAW_SPLINE: u8 = 0x06;
pub const TEST_BOX: u8 = 0x07;
pub const JUMP: u8 = 0x08;
pub const CONDITIONAL_JUMP: u8 = 0x09;
pub const CALL: u8 = 0x0A;
pub const RETURN: u8 = 0x0B;
pub const END: u8 = 0x0C;
pub const SIGNAL: u8 = 0x0E;
pub const FINISH: u8 = 0x0F;
pub const BASE: u8 = 0x10;
pub const VERTEX_TYPE: u8 = 0x12;
/// The bit of the vertex type for through mode.
pub const THROUGH: u32 = 1 << 23;
pub const OFFSET: u8 = 0x13;
pub const ORIGIN: u8 = 0x14;
pub const REGION_START: u8 = 0x15;
pub const REGION_END: u8 = 0x16;

pub const LIGHTING_ON: u8 = 0x17;
pub const LIGHT_ON: u8 = 0x18;
pub const DEPTH_CLAMP_ON: u8 = 0x1C;
pub const CULLING_ON: u8 = 0x1D;
pub const TEXTURE_ON: u8 = 0x1E;
pub const FOG_ON: u8 = 0x1F;
pub const DITHER_ON: u8 = 0x20;
pub const BLEND_ON: u8 = 0x21;
pub const ALPHA_TEST_ON: u8 = 0x22;
pub const DEPTH_TEST_ON: u8 = 0x23;
pub const STENCIL_TEST_ON: u8 = 0x24;
pub const SMOOTH_EDGES_ON: u8 = 0x25;
pub const PATCH_CULLING_ON: u8 = 0x26;
pub const COLOR_TEST_ON: u8 = 0x27;
pub const LOGIC_ON: u8 = 0x28;

pub const BONE_MATRIX: u8 = 0x2A;
pub const MORPH_WEIGHT: u8 = 0x2C;
pub const PATCH_DIVISIONS: u8 = 0x36;
pub const PATCH_PRIMITIVE: u8 = 0x37;
pub const PATCH_FRONT_FACE: u8 = 0x38;
pub const WORLD_MATRIX: u8 = 0x3A;
pub const VIEW_MATRIX: u8 = 0x3C;
pub const PROJECTION_MATRIX: u8 = 0x3E;
pub const TEXTURE_MATRIX: u8 = 0x40;
pub const VIEWPORT_SCALE: u8 = 0x42;
pub const VIEWPORT_CENTER: u8 = 0x45;
pub const TEXTURE_SCALE: u8 = 0x48;
pub const TEXTURE_OFFSET: u8 = 0x4A;
pub const SCREEN_OFFSET: u8 = 0x4C;
pub const SMOOTH_SHADING: u8 = 0x50;
pub const REVERSED_NORMALS: u8 = 0x51;

pub const VERTEX_COLORS: u8 = 0x53;
pub const MATERIAL_EMISSIVE: u8 = 0x54;
pub const MATERIAL_AMBIENT: u8 = 0x55;
pub const MATERIAL_DIFFUSE: u8 = 0x56;
pub const MATERIAL_SPECULAR: u8 = 0x57;
pub const MATERIAL_ALPHA: u8 = 0x58;
pub const SPECULAR_POWER: u8 = 0x5B;
pub const AMBIENT_LIGHT: u8 = 0x5C;
pub const AMBIENT_LIGHT_ALPHA: u8 = 0x5D;
pub const SEPARATE_SPECULAR: u8 = 0x5E;
pub const LIGHT_TYPE: u8 = 0x5F;
pub const LIGHT_POSITION: u8 = 0x63;
pub const LIGHT_DIRECTION: u8 = 0x6F;
pub const LIGHT_ATTENUATION: u8 = 0x7B;
pub const SPOT_EXPONENT: u8 = 0x87;
pub const SPOT_CUTOFF: u8 = 0x8B;
pub const LIGHT_COLOR: u8 = 0x8F;

pub const CULLING_ORDER: u8 = 0x9B;
pub const COLOR_BUFFER: u8 = 0x9C;
pub const COLOR_BUFFER_STRIDE: u8 = 0x9D;
pub const DEPTH_BUFFER: u8 = 0x9E;
pub const DEPTH_BUFFER_STRIDE: u8 = 0x9F;
pub const TEXTURE_ADDRESS: u8 = 0xA0;
pub const TEXTURE_STRIDE: u8 = 0xA8;
pub const PALETTE_ADDRESS: u8 = 0xB0;
pub const PALETTE_ADDRESS_HIGH: u8 = 0xB1;
pub const COPY_SOURCE: u8 = 0xB2;
pub const COPY_SOURCE_STRIDE: u8 = 0xB3;
pub const COPY_DESTINATION: u8 = 0xB4;
pub const COPY_DESTINATION_STRIDE: u8 = 0xB5;
pub const TEXTURE_SIZE: u8 = 0xB8;
pub const TEXTURE_MAPPING: u8 = 0xC0;
pub const TEXTURE_MAPPING_LIGHTS: u8 = 0xC1;
pub const TEXTURE_MODE: u8 = 0xC2;
pub const TEXTURE_FORMAT: u8 = 0xC3;
pub const LOAD_PALETTE: u8 = 0xC4;
pub const PALETTE_FORMAT: u8 = 0xC5;
pub const TEXTURE_FILTER: u8 = 0xC6;
pub const TEXTURE_CLAMP: u8 = 0xC7;
pub const TEXTURE_LEVEL: u8 = 0xC8;
pub const TEXTURE_EFFECT: u8 = 0xC9;
pub const TEXTURE_COLOR: u8 = 0xCA;

pub const FOG_END: u8 = 0xCD;
pub const FOG_SLOPE: u8 = 0xCE;
pub const FOG_COLOR: u8 = 0xCF;
pub const TEXTURE_LEVEL_SLOPE: u8 = 0xD0;
pub const PIXEL_FORMAT: u8 = 0xD2;
pub const CLEAR_MODE: u8 = 0xD3;
pub const SCISSOR_START: u8 = 0xD4;
pub const SCISSOR_END: u8 = 0xD5;
pub const DEPTH_MINIMUM: u8 = 0xD6;
pub const DEPTH_MAXIMUM: u8 = 0xD7;
pub const COLOR_TEST: u8 = 0xD8;
pub const COLOR_REFERENCE: u8 = 0xD9;
pub const COLOR_TEST_MASK: u8 = 0xDA;
pub const ALPHA_TEST: u8 = 0xDB;
pub const STENCIL_TEST: u8 = 0xDC;
pub const STENCIL_OPERATIONS: u8 = 0xDD;
pub const DEPTH_TEST: u8 = 0xDE;
pub const BLEND: u8 = 0xDF;
pub const BLEND_FIXED_SOURCE: u8 = 0xE0;
pub const BLEND_FIXED_DESTINATION: u8 = 0xE1;
pub const DITHER: u8 = 0xE2;
pub const LOGIC: u8 = 0xE6;
pub const DEPTH_WRITE_OFF: u8 = 0xE7;
pub const COLOR_MASK: u8 = 0xE8;
pub const ALPHA_MASK: u8 = 0xE9;
pub const START_COPY: u8 = 0xEA;
pub const COPY_SOURCE_START: u8 = 0xEB;
pub const COPY_DESTINATION_START: u8 = 0xEC;
pub const COPY_SIZE: u8 = 0xEE;
/// The first and the last command of a single vertex. `DRAW_VERTEX` is between them.
pub const VERTEX_X: u8 = 0xF0;
/// U, V and Q.
pub const VERTEX_U: u8 = 0xF3;
pub const VERTEX_COLOR: u8 = 0xF6;
pub const DRAW_VERTEX: u8 = 0xF7;
pub const VERTEX_FOG: u8 = 0xF8;
pub const VERTEX_SECOND_COLOR: u8 = 0xF9;
pub const SECOND_NOP: u8 = 0xFF;
