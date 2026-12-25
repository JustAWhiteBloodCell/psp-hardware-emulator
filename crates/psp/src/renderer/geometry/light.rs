//! The lights and the material of a draw, for the shader `light.glsl`.
//! See docs/hardware/graphics-engine.md#light

use psp_core::graphics_engine::state::{Light, State};

/// A kind of light, and the components of a light.
const DIRECTIONAL: u32 = 0;
pub const DIFFUSE_AND_SPECULAR: u32 = 1;
const LARGEST_POWER: f32 = 496.0;

/// The block in the shader has the same sequence.
#[derive(Clone, Copy, Default)]
pub struct Lighting {
    /// Only the first `count` lights are on.
    lights: [LightBlock; 4],
    viewer: [f32; 3],
    power: f32,
    emissive: u32,
    ambient: u32,
    diffuse: u32,
    specular: u32,
    /// The parts of the material that use the color of the vertex.
    vertex_colors: u32,
    ambient_light: u32,
    count: u32,
    is_on: u32,
    has_second_color: u32,
}

#[derive(Clone, Copy, Default)]
struct LightBlock {
    /// A directional light has a direction with the length 1.
    position: [f32; 3],
    kind: u32,
    direction: [f32; 3],
    spot_limit: f32,
    attenuation: [f32; 3],
    spot_power: f32,
    ambient: u32,
    diffuse: u32,
    specular: u32,
    components: u32,
}

impl Lighting {
    /// The structure in the shader has the same sequence. It ends at a multiple of 16 bytes.
    pub fn words(&self) -> impl Iterator<Item = u32> {
        let [x, y, z] = self.viewer.map(f32::to_bits);
        let numbers = [
            x,
            y,
            z,
            self.power.to_bits(),
            self.emissive,
            self.ambient,
            self.diffuse,
            self.specular,
            self.vertex_colors,
            self.ambient_light,
            self.count,
            self.is_on,
            self.has_second_color,
            0,
            0,
            0,
        ];
        self.lights
            .iter()
            .flat_map(LightBlock::words)
            .chain(numbers)
    }

    pub fn new(state: &State) -> Self {
        if !state.is_lighting_on() {
            return Self::default();
        }
        let material = state.material();
        let mut lights = [LightBlock::default(); 4];
        let mut count = 0;
        for (block, light) in lights.iter_mut().zip(enabled_lights(state)) {
            *block = LightBlock::new(&light);
            count += 1;
        }
        let has_vertex_color = state.vertex_type().color != 0;
        Self {
            lights,
            viewer: viewer(state),
            power: short_power(material.specular_power),
            emissive: material.emissive,
            ambient: material.ambient,
            diffuse: material.diffuse,
            specular: material.specular,
            vertex_colors: if has_vertex_color {
                material.vertex_colors
            } else {
                0
            },
            ambient_light: state.ambient_light(),
            count,
            is_on: 1,
            has_second_color: state.has_separate_specular().into(),
        }
    }
}

impl LightBlock {
    /// The structure `Light` in the shader has the same sequence.
    fn words(&self) -> impl Iterator<Item = u32> {
        let [x, y, z] = self.position;
        let [turned_x, turned_y, turned_z] = self.direction;
        let [constant, linear, quadratic] = self.attenuation;
        [
            x.to_bits(),
            y.to_bits(),
            z.to_bits(),
            self.kind,
            turned_x.to_bits(),
            turned_y.to_bits(),
            turned_z.to_bits(),
            self.spot_limit.to_bits(),
            constant.to_bits(),
            linear.to_bits(),
            quadratic.to_bits(),
            self.spot_power.to_bits(),
            self.ambient,
            self.diffuse,
            self.specular,
            self.components,
        ]
        .into_iter()
    }

    fn new(light: &Light) -> Self {
        Self {
            position: if is_directional(light) {
                to_direction(light.position)
            } else {
                light.position
            },
            kind: light.kind,
            direction: to_direction(light.direction),
            spot_limit: light.spot_cutoff,
            attenuation: light.attenuation,
            spot_power: short_power(light.spot_exponent),
            ambient: light.ambient,
            diffuse: light.diffuse,
            specular: light.specular,
            components: light.components,
        }
    }
}

pub fn is_directional(light: &Light) -> bool {
    light.kind == DIRECTIONAL
}

fn enabled_lights(state: &State) -> impl Iterator<Item = Light> {
    let lights = (0..4).map(|index| state.light(index));
    lights.filter(|light| light.is_on)
}

/// The direction to the viewer in world coordinates, with the length 1.
pub fn viewer(state: &State) -> [f32; 3] {
    let view = state.view_matrix();
    match to_direction([view[2], view[5], view[8]]) {
        [0.0, 0.0, 0.0] => [0.0, 0.0, 1.0],
        direction => direction,
    }
}

/// Gives the length 1. A vector with the length 0 does not change.
fn to_direction([x, y, z]: [f32; 3]) -> [f32; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    if length == 0.0 {
        return [x, y, z];
    }
    [x / length, y / length, z / length]
}

/// A power has 5 bits and a limit.
fn short_power(power: f32) -> f32 {
    if power.is_nan() && power.is_sign_negative() {
        return 0.0;
    }
    if power.is_nan() || power >= 512.0 {
        return LARGEST_POWER;
    }
    f32::from_bits(power.to_bits() & 0xFFF8_0000)
}
