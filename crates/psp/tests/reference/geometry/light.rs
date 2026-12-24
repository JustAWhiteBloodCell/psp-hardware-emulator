//! See docs/hardware/graphics-engine.md#light

use super::vector::{dot, normalize, normalize_or_z};
use psp_core::graphics_engine::state::{Light, Material, State};

pub const DIRECTIONAL: u32 = 0;
const POINT: u32 = 1;
pub const DIFFUSE_AND_SPECULAR: u32 = 1;
const POWERED_DIFFUSE: u32 = 2;

/// The first color, and the second color without alpha.
pub type Colors = ([f32; 4], [f32; 3]);

/// The position and the normal of a vertex in world coordinates.
pub struct Surface {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

/// The strengths of the three parts of one light.
struct Strengths {
    ambient: f32,
    diffuse: f32,
    specular: f32,
}

pub fn light(surface: &Surface, vertex_color: [u8; 4], state: &State) -> Colors {
    let material = material(vertex_color, state);
    let mut color = add(
        channels(material.emissive),
        ambient(material.ambient, state.ambient_light()),
    );
    let mut specular = [0; 4];
    let viewer = viewer(state);
    for light in (0..4).map(|index| state.light(index)).filter(|l| l.is_on) {
        let strengths = strengths(&light, surface, viewer, material.specular_power);
        color = add(
            color,
            part(material.ambient, light.ambient, strengths.ambient),
        );
        color = add(
            color,
            part(material.diffuse, light.diffuse, strengths.diffuse),
        );
        let shine = part(material.specular, light.specular, strengths.specular);
        specular = add(specular, shine);
    }
    if state.has_separate_specular() {
        let [red, green, blue, _] = to_color(specular);
        return (to_color(color), [red, green, blue]);
    }
    (to_color(add(color, specular)), [0.0; 3])
}

/// The direction to the viewer in world coordinates.
pub fn viewer(state: &State) -> [f32; 3] {
    let view = state.view_matrix();
    normalize_or_z([view[2], view[5], view[8]])
}

pub fn unlit_color(vertex_color: [u8; 4], state: &State) -> [f32; 4] {
    if state.vertex_type().color == 0 {
        return state.material().ambient.to_le_bytes().map(f32::from);
    }
    vertex_color.map(f32::from)
}

/// The vertex color replaces the selected colors of the material.
fn material(vertex_color: [u8; 4], state: &State) -> Material {
    let mut material = state.material();
    if state.vertex_type().color == 0 {
        return material;
    }
    let vertex_color = u32::from_le_bytes(vertex_color);
    let parts = [
        &mut material.ambient,
        &mut material.diffuse,
        &mut material.specular,
    ];
    for (bit, color) in parts.into_iter().enumerate() {
        if material.vertex_colors & 1 << bit != 0 {
            *color = vertex_color;
        }
    }
    material
}

fn strengths(light: &Light, surface: &Surface, viewer: [f32; 3], power: f32) -> Strengths {
    let (direction, ambient) = direction_and_strength(light, surface.position);
    let mut angle = dot(surface.normal, direction);
    if light.components == POWERED_DIFFUSE {
        angle = raise(angle, power);
    }
    let has_specular = light.components == DIFFUSE_AND_SPECULAR && angle >= 0.0;
    let middle = normalize_or_z(std::array::from_fn(|axis| direction[axis] + viewer[axis]));
    let shine = raise(dot(surface.normal, middle), power);
    Strengths {
        ambient,
        diffuse: ambient * angle.max(0.0),
        specular: if has_specular {
            ambient * shine.max(0.0)
        } else {
            0.0
        },
    }
}

/// The direction to the light, and its strength at this position.
fn direction_and_strength(light: &Light, position: [f32; 3]) -> ([f32; 3], f32) {
    if light.kind == DIRECTIONAL {
        return (normalize_or_z(light.position), 1.0);
    }
    let to_light = std::array::from_fn(|axis| light.position[axis] - position[axis]);
    let distance = normalize(to_light).1;
    let direction = normalize_or_z(to_light);
    let strength = 1.0 / dot(light.attenuation, [1.0, distance, distance * distance]);
    // A result that is not a number also becomes 0.
    let strength = if strength > 0.0 {
        strength.min(1.0)
    } else {
        0.0
    };
    if light.kind == POINT {
        return (direction, strength);
    }
    (direction, strength * spot(light, direction))
}

fn spot(light: &Light, direction: [f32; 3]) -> f32 {
    let angle = dot(normalize(light.direction).0, direction);
    if angle < light.spot_cutoff {
        return 0.0;
    }
    raise(angle, light.spot_exponent)
}

/// The GE does not change a base of 0 or less.
fn raise(base: f32, power: f32) -> f32 {
    if power <= 0.0 {
        1.0
    } else if base > 0.0 {
        base.powf(power)
    } else {
        base
    }
}

/// Red, green, blue and alpha.
fn channels(color: u32) -> [u32; 4] {
    color.to_le_bytes().map(u32::from)
}

fn factors(color: u32) -> [u32; 4] {
    channels(color).map(|value| value * 2 + 1)
}

fn ambient(material: u32, light: u32) -> [u32; 4] {
    let (material, light) = (factors(material), factors(light));
    std::array::from_fn(|channel| (material[channel] * light[channel]) >> 10)
}

/// The color that one part of a light adds.
fn part(material: u32, light: u32, strength: f32) -> [u32; 4] {
    let (material, light) = (factors(material), factors(light));
    let strength = ((strength * 512.0 + 1.0).ceil() as u32).min(512);
    std::array::from_fn(|channel| (material[channel] * light[channel] * strength) >> 19)
}

fn add(first: [u32; 4], second: [u32; 4]) -> [u32; 4] {
    std::array::from_fn(|channel| first[channel] + second[channel])
}

fn to_color(sum: [u32; 4]) -> [f32; 4] {
    sum.map(|value| f32::from(value.min(255) as u8))
}
