use crate::{
    commands::{Commands, IDENTITY, VIEW},
    geometry::*,
};

const VERTEX_TYPE: u32 = 0x12;
const COLOR_8888: u32 = 7 << 2;
const LIGHTING: u32 = 0x17;
const LIGHT_ON: u32 = 0x18;
const REVERSED_NORMALS: u32 = 0x51;
const VERTEX_COLORS: u32 = 0x53;
const EMISSIVE: u32 = 0x54;
const MATERIAL_AMBIENT: u32 = 0x55;
const MATERIAL_DIFFUSE: u32 = 0x56;
const MATERIAL_SPECULAR: u32 = 0x57;
const MATERIAL_ALPHA: u32 = 0x58;
const POWER: u32 = 0x5B;
const AMBIENT_LIGHT: u32 = 0x5C;
const AMBIENT_LIGHT_ALPHA: u32 = 0x5D;
const SEPARATE_SPECULAR: u32 = 0x5E;
const TEXTURE: u32 = 0x1E;
const TEXTURE_EFFECT: u32 = 0xC9;
const LIGHT_TYPE: u32 = 0x5F;
const POSITION: u32 = 0x63;
const DIRECTION: u32 = 0x6F;
const ATTENUATION: u32 = 0x7B;
const SPOT_EXPONENT: u32 = 0x87;
const SPOT_LIMIT: u32 = 0x8B;
const LIGHT_AMBIENT: u32 = 0x8F;
const LIGHT_DIFFUSE: u32 = 0x90;
const LIGHT_SPECULAR: u32 = 0x91;

const POINT: u32 = 1 << 8;
const SPOT: u32 = 2 << 8;
const WITH_SPECULAR: u32 = 1;
const POWERED_DIFFUSE: u32 = 2;
const WHITE: u32 = 0xFF_FFFF;

/// The vertex is at the point 0, and its normal is Z.
const VERTEX: Vertex = Vertex {
    position: [0.0; 3],
    normal: [0.0, 0.0, 4.0],
    texture: [0.0; 2],
    color: [128, 64, 0, 200],
    weights: [0.0; 8],
    effects: Effects::NONE,
};

fn result(vertex: &Vertex, commands: &Commands) -> ClipVertex {
    transform(vertex, commands.run().state())
}

fn red(commands: &Commands) -> f32 {
    result(&VERTEX, commands).color[0]
}

/// Light 0 is on, but all colors are 0.
fn lit() -> Commands {
    Commands::new().number(LIGHTING, 1).number(LIGHT_ON, 1)
}

/// A light with this type and a white diffuse color.
fn diffuse(kind: u32, position: [f32; 3]) -> Commands {
    lit()
        .number(MATERIAL_DIFFUSE, WHITE)
        .number(LIGHT_DIFFUSE, WHITE)
        .number(LIGHT_TYPE, kind)
        .floats(POSITION, &position)
}

fn specular(position: [f32; 3], power: f32) -> Commands {
    lit()
        .number(MATERIAL_SPECULAR, WHITE)
        .number(LIGHT_SPECULAR, WHITE)
        .number(LIGHT_TYPE, WITH_SPECULAR)
        .float(POWER, power)
        .floats(POSITION, &position)
}

#[test]
fn the_ambient_light_is_a_product_of_two_colors() {
    let commands = lit()
        .number(MATERIAL_AMBIENT, 0x80_80_FF)
        .number(AMBIENT_LIGHT, 0x80_FF_FF)
        .number(MATERIAL_ALPHA, 128)
        .number(AMBIENT_LIGHT_ALPHA, 255);
    let color = result(&VERTEX, &commands).color;
    assert_eq!(color, [255.0, 128.0, 64.0, 128.0]);
    let with_emissive = result(&VERTEX, &commands.number(EMISSIVE, 0x01_02_03)).color;
    assert_eq!(with_emissive, [255.0, 130.0, 65.0, 128.0]);
}

#[test]
fn a_directional_light_uses_the_angle() {
    // The product of the colors is 255, and the result is 511 * (2 * S + 1) / 2^10. S is 256 * D.
    for (position, expected) in [
        ([0.0, 0.0, 9.0], 255.0),
        ([0.0, 3.0, 4.0], 204.0),
        ([0.0, 24.0, 7.0], 71.0),
        ([0.0, 1.0, 0.0], 0.0),
        ([0.0, 0.0, -1.0], 0.0),
        ([0.0, 0.0, 0.0], 0.0),
    ] {
        assert_eq!(red(&diffuse(0, position)), expected, "{position:?}");
    }
}

#[test]
fn the_product_of_the_two_colors_has_8_bits() {
    let commands = diffuse(0, [0.0, 12.0, 5.0])
        .number(MATERIAL_DIFFUSE, 40)
        .number(LIGHT_DIFFUSE, 100);
    // 81 * 201 / 2^10 is 15, S is 98, and 31 * 197 / 2^10 is 5.
    assert_eq!(red(&commands), 5.0);
}

#[test]
fn a_light_that_is_off_adds_nothing() {
    let commands = diffuse(0, [0.0, 0.0, 1.0]);
    assert_eq!(red(&commands.number(LIGHT_ON, 0)), 0.0);
}

#[test]
fn without_light_the_color_is_from_the_vertex_or_the_ambient_material() {
    let commands = Commands::new()
        .number(MATERIAL_AMBIENT, 0x03_02_01)
        .number(MATERIAL_ALPHA, 4);
    let color = |kind| result(&VERTEX, &commands.clone().number(VERTEX_TYPE, kind)).color;
    assert_eq!(color(COLOR_8888), [128.0, 64.0, 0.0, 200.0]);
    assert_eq!(color(0), [1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn unusual_values_give_a_color() {
    // The light is at the vertex, so the distance is 0.
    let at_vertex = diffuse(POINT, [0.0; 3]);
    assert_eq!(
        red(&at_vertex.clone().floats(ATTENUATION, &[0.0; 3])),
        255.0
    );
    // Infinity * 0 is not a number.
    let not_a_number = at_vertex.floats(ATTENUATION, &[1.0, f32::INFINITY, 0.0]);
    assert_eq!(red(&not_a_number), 0.0);
}

#[test]
fn the_direction_of_the_normal_can_change() {
    let commands = diffuse(0, [0.0, 0.0, -1.0]);
    assert_eq!(red(&commands.clone().number(REVERSED_NORMALS, 1)), 255.0);
}

#[test]
fn a_normal_with_the_length_0_gets_no_light() {
    let vertex = Vertex {
        normal: [0.0; 3],
        ..VERTEX
    };
    for position in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]] {
        for commands in [diffuse(0, position), specular(position, 2.0)] {
            assert_eq!(result(&vertex, &commands).color[0], 0.0, "{position:?}");
        }
    }
}

/// The direction to the viewer is Z.
#[test]
fn a_directional_light_at_0_has_only_a_specular_part() {
    let vertex = Vertex {
        normal: [0.0, 3.0, 4.0],
        ..VERTEX
    };
    let red = |commands: &Commands| result(&vertex, commands).color[0];
    assert_eq!(red(&diffuse(0, [0.0; 3])), 0.0);
    let same = red(&specular([0.0, 0.0, 1.0], 1.0));
    assert_eq!((red(&specular([0.0; 3], 1.0)), same), (204.0, 204.0));
}

#[test]
fn a_point_light_becomes_weaker_with_the_distance() {
    for (attenuation, expected) in [
        ([1.0, 0.0, 0.0], 255.0),
        ([0.0, 1.0, 0.0], 64.0),
        ([0.0, 0.0, 0.25], 64.0),
        ([0.5, 0.0, 0.0], 255.0),
        ([-1.0, 0.0, 0.0], 0.0),
    ] {
        let commands = diffuse(POINT, [0.0, 0.0, 4.0]).floats(ATTENUATION, &attenuation);
        assert_eq!(red(&commands), expected, "{attenuation:?}");
    }
}

#[test]
fn a_point_light_uses_the_position_of_the_vertex() {
    let commands = diffuse(POINT, [1.0, 3.0, 5.0]).floats(ATTENUATION, &[1.0, 0.0, 0.0]);
    let vertex = Vertex {
        position: [1.0, 0.0, 1.0],
        ..VERTEX
    };
    assert_eq!(result(&vertex, &commands).color[0], 204.0);
}

#[test]
fn the_ambient_part_of_a_light_has_no_angle() {
    let commands = lit()
        .number(MATERIAL_AMBIENT, WHITE)
        .number(LIGHT_AMBIENT, 0x80)
        .number(LIGHT_TYPE, POINT)
        .floats(POSITION, &[0.0, 0.0, -4.0])
        .floats(ATTENUATION, &[0.0, 0.5, 0.0]);
    // 511 * 257 / 2^10 is 128, and 257 * 257 / 2^10 is 64. The ambient light of the scene is 0, and 511 * 1 / 2^10 is also 0.
    assert_eq!(red(&commands), 64.0);
}

#[test]
fn a_spot_light_has_a_limit_and_an_exponent() {
    let commands = diffuse(SPOT, [0.0, 3.0, 4.0])
        .floats(ATTENUATION, &[1.0, 0.0, 0.0])
        .floats(DIRECTION, &[0.0, 0.0, 2.0]);
    for (exponent, limit, expected) in [
        (0.0, 0.5, 204.0),
        (1.0, 0.5, 163.0),
        (2.0, 0.5, 122.0),
        (0.0, 0.875, 0.0),
    ] {
        let commands = commands
            .clone()
            .float(SPOT_EXPONENT, exponent)
            .float(SPOT_LIMIT, limit);
        assert_eq!(red(&commands), expected, "{exponent}, {limit}");
    }
}

#[test]
fn powered_diffuse_uses_the_power_of_the_material() {
    let commands = diffuse(POWERED_DIFFUSE, [0.0, 3.0, 4.0]);
    // The logarithm of 0.8 is -0.4 on a line from 0.5 to 1. Two times this is -0.8, which gives 0.6.
    assert_eq!(red(&commands.clone().float(POWER, 2.0)), 153.0);
    assert_eq!(red(&commands.float(POWER, 0.0)), 255.0);
}

#[test]
fn a_power_has_5_bits_and_a_limit() {
    let with_power = |y, power| red(&specular([0.0, y, 1.0], power));
    for (power, same) in [
        (2.109375, 2.0),
        (511.0, 496.0),
        (512.0, 496.0),
        (f32::INFINITY, 496.0),
        (f32::NAN, 496.0),
        (-f32::NAN, 0.0),
    ] {
        assert_eq!(with_power(0.125, power), with_power(0.125, same), "{power}");
    }
    for (y, first, second) in [(1.0, 2.0, 2.125), (0.125, 480.0, 496.0)] {
        assert_ne!(with_power(y, first), with_power(y, second), "{first}");
    }
}

#[test]
fn the_specular_part_uses_the_direction_between_the_light_and_the_viewer() {
    for (position, power, expected) in [
        ([0.0, 0.0, 1.0], 8.0, 255.0),
        ([0.0, 1.0, 0.0], 1.0, 181.0),
        ([0.0, 1.0, 0.0], 0.0, 255.0),
        ([0.0, 1.0, -0.5], 1.0, 0.0),
    ] {
        let commands = specular(position, power);
        assert_eq!(red(&commands), expected, "{position:?}, {power}");
        // A light without this component adds nothing.
        assert_eq!(red(&commands.number(LIGHT_TYPE, 0)), 0.0);
    }
}

#[test]
fn the_view_matrix_turns_the_direction_to_the_viewer() {
    let mut view = IDENTITY;
    // The third row is the direction. Its length has no effect.
    (view[2], view[5], view[8]) = (2.0, 0.0, 0.0);
    let turned = specular([0.0, 0.0, 1.0], 2.0).matrix(VIEW, &view);
    let same = specular([1.0, 0.0, 0.0], 2.0);
    assert_eq!(red(&turned), red(&same));
    assert_ne!(red(&turned), red(&specular([0.0, 0.0, 1.0], 2.0)));
}

#[test]
fn the_specular_part_can_go_into_the_second_color() {
    let commands = specular([0.0, 1.0, 0.0], 1.0).number(EMISSIVE, 0xFF);
    let vertex = result(&VERTEX, &commands);
    assert_eq!(vertex.color[..3], [255.0, 181.0, 181.0]);
    assert_eq!(vertex.second_color, [0.0; 3]);
    let vertex = result(&VERTEX, &commands.number(SEPARATE_SPECULAR, 1));
    assert_eq!(vertex.color[..3], [255.0, 0.0, 0.0]);
    assert_eq!(vertex.second_color, [181.0; 3]);
}

#[test]
fn a_texture_that_doubles_also_doubles_the_second_color() {
    let effect = |number| Commands::new().number(TEXTURE_EFFECT, number);
    let add = |commands: Commands| {
        let engine = commands.run();
        add_second_color([100, 200, 0], [10, 60, 127], engine.state())
    };
    let is_doubled = 1 << 16;
    assert_eq!(add(effect(is_doubled)), [110, 255, 127]);
    assert_eq!(add(effect(0).number(TEXTURE, 1)), [110, 255, 127]);
    assert_eq!(add(effect(is_doubled).number(TEXTURE, 1)), [120, 255, 254]);
}

#[test]
fn the_vertex_color_can_replace_each_color_of_the_material() {
    let commands = diffuse(0, [0.0, 0.0, 1.0])
        .number(VERTEX_TYPE, COLOR_8888)
        .number(MATERIAL_ALPHA, 255)
        .number(AMBIENT_LIGHT, WHITE)
        .number(AMBIENT_LIGHT_ALPHA, 255);
    let color = |bits| result(&VERTEX, &commands.clone().number(VERTEX_COLORS, bits)).color;
    assert_eq!(color(0), [255.0, 255.0, 255.0, 255.0]);
    assert_eq!(color(1), [255.0, 255.0, 255.0, 200.0]);
    assert_eq!(color(2), [128.0, 64.0, 0.0, 255.0]);
    assert_eq!(color(3), [255.0, 128.0, 0.0, 200.0]);
    let no_color = commands
        .clone()
        .number(VERTEX_TYPE, 0)
        .number(VERTEX_COLORS, 2);
    assert_eq!(red(&no_color), 255.0);
}
