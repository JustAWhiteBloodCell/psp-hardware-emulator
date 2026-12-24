//! Lights and materials. A color has red in its lowest byte.

use super::State;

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
        todo!()
    }

    /// The index is 0 to 3.
    pub fn light(&self, _index: u8) -> Light {
        todo!()
    }

    /// This color has an alpha value.
    pub fn ambient_light(&self) -> u32 {
        todo!()
    }

    pub fn has_separate_specular(&self) -> bool {
        todo!()
    }

    pub fn material(&self) -> Material {
        todo!()
    }
}
