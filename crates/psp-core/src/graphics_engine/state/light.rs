//! Lights and materials. A color has red in its lowest byte.

use super::State;
use crate::graphics_engine::command;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub is_on: bool,
    pub kind: u32,
    pub components: u32,
    pub position: [f32; 3],
    pub direction: [f32; 3],
    /// Constant, linear and quadratic.
    pub attenuation: [f32; 3],
    pub spot_exponent: f32,
    /// The cosine of the angle.
    pub spot_cutoff: f32,
    pub ambient: u32,
    pub diffuse: u32,
    pub specular: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// The parts that use the color of the vertex. Bit 0 is ambient, 1 is diffuse, 2 is specular.
    pub vertex_colors: u32,
    pub emissive: u32,
    /// This color has an alpha value.
    pub ambient: u32,
    pub diffuse: u32,
    pub specular: u32,
    pub specular_power: f32,
}

impl State {
    pub fn is_lighting_on(&self) -> bool {
        self.flag(command::LIGHTING_ON)
    }

    /// The index is 0 to 3.
    pub fn light(&self, index: u8) -> Light {
        let kind = command::LIGHT_TYPE + index;
        let color = command::LIGHT_COLOR + index * 3;
        Light {
            is_on: self.flag(command::LIGHT_ON + index),
            kind: self.bits(kind, 8, 2),
            components: self.bits(kind, 0, 2),
            position: self.floats(command::LIGHT_POSITION + index * 3),
            direction: self.floats(command::LIGHT_DIRECTION + index * 3),
            attenuation: self.floats(command::LIGHT_ATTENUATION + index * 3),
            spot_exponent: self.float(command::SPOT_EXPONENT + index),
            spot_cutoff: self.float(command::SPOT_CUTOFF + index),
            ambient: self.argument(color),
            diffuse: self.argument(color + 1),
            specular: self.argument(color + 2),
        }
    }

    /// This color has an alpha value.
    pub fn ambient_light(&self) -> u32 {
        self.color_with_alpha(command::AMBIENT_LIGHT, command::AMBIENT_LIGHT_ALPHA)
    }

    pub fn has_separate_specular(&self) -> bool {
        self.flag(command::SEPARATE_SPECULAR)
    }

    pub fn material(&self) -> Material {
        Material {
            vertex_colors: self.bits(command::VERTEX_COLORS, 0, 3),
            emissive: self.argument(command::MATERIAL_EMISSIVE),
            ambient: self.color_with_alpha(command::MATERIAL_AMBIENT, command::MATERIAL_ALPHA),
            diffuse: self.argument(command::MATERIAL_DIFFUSE),
            specular: self.argument(command::MATERIAL_SPECULAR),
            specular_power: self.float(command::SPECULAR_POWER),
        }
    }
}
