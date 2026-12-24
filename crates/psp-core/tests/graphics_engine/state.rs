use super::*;
use psp_core::{graphics_engine::state::*, screen::PixelFormat};

/// The highest 24 bits of an `f32`.
const ONE: u32 = 0x3F_8000;
const TWO: u32 = 0x40_0000;
const HALF: u32 = 0x3F_0000;

/// Y is in bits 10 to 19.
fn pair(x: u32, y: u32) -> u32 {
    y << 10 | x
}

/// The state after commands with these numbers and arguments.
fn state(commands: &[(u32, u32)]) -> GraphicsEngine {
    let mut list: Vec<u32> = commands
        .iter()
        .map(|&(number, argument)| number << 24 | argument)
        .collect();
    list.push(END);
    let mut bench = Bench::new();
    bench.run(&list).unwrap();
    bench.engine
}

#[test]
fn the_buffers_are_in_the_graphics_memory() {
    let commands = [
        (0x9C, 0x08_8000),
        (0x9D, 0x04_0200),
        (0x9E, 0x11_0000),
        (0x9F, 0x04_0100),
        (0xD2, 3),
    ];
    let engine = state(&commands);
    let color = ColorBuffer {
        address: PhysAddr(0x0408_8000),
        stride: 512,
        format: PixelFormat::Rgba8888,
    };
    let depth = DepthBuffer {
        address: PhysAddr(0x0411_0000),
        stride: 256,
    };
    assert_eq!(engine.state().color_buffer(), color);
    assert_eq!(engine.state().depth_buffer(), depth);
}

#[test]
fn the_formats_have_the_sequence_of_the_ge() {
    let formats = [
        PixelFormat::Rgb565,
        PixelFormat::Rgba5551,
        PixelFormat::Rgba4444,
        PixelFormat::Rgba8888,
    ];
    for (number, format) in (0..).zip(formats) {
        let engine = state(&[(0xD2, number), (0xC5, number)]);
        assert_eq!(engine.state().color_buffer().format, format);
        assert_eq!(engine.state().palette().format, format);
    }
}

#[test]
fn the_vertex_type_has_nine_parts() {
    let argument = 1 << 23 | 7 << 18 | 2 << 14 | 2 << 11 | 1 << 9 | 3 << 7 | 2 << 5 | 7 << 2 | 1;
    let vertex_type = VertexType {
        texture: 1,
        color: 7,
        normal: 2,
        position: 3,
        weight: 1,
        index: 2,
        weight_count: 3,
        morph_count: 8,
        is_through: true,
    };
    assert_eq!(
        state(&[(0x12, argument)]).state().vertex_type(),
        vertex_type
    );
}

#[test]
fn the_screen_has_a_viewport_and_limits() {
    let engine = state(&[
        (0x42, ONE),
        (0x43, TWO),
        (0x44, HALF),
        (0x45, TWO),
        (0x46, HALF),
        (0x47, ONE),
        (0x4C, 0x7108),
        (0x4D, 0x0010),
        (0x15, pair(1, 2)),
        (0x16, pair(479, 271)),
        (0xD4, pair(3, 4)),
        (0xD5, pair(200, 100)),
        (0xD6, 0x1234),
        (0xD7, 0xFFFF),
        (0x1C, 1),
    ]);
    let viewport = Viewport {
        scale: [1.0, 2.0, 0.5],
        center: [2.0, 0.5, 1.0],
    };
    let area = |start, end| Area { start, end };
    let state = engine.state();
    assert_eq!(state.viewport(), viewport);
    assert_eq!(state.screen_offset(), (1808.5, 1.0));
    assert_eq!(state.region(), area((1, 2), (479, 271)));
    assert_eq!(state.scissor(), area((3, 4), (200, 100)));
    assert_eq!(state.depth_range(), (0x1234, 0xFFFF));
    assert!(state.is_depth_clamped());
}

#[test]
fn each_matrix_has_its_values() {
    let fill = |select: u32, first: u32, value: u32, count: usize| {
        let mut commands = vec![(select, first)];
        commands.extend(vec![(select + 1, value); count]);
        commands
    };
    let commands = [
        fill(0x2A, 84, ONE, 12),
        fill(0x3A, 0, TWO, 12),
        fill(0x3C, 0, HALF, 12),
        fill(0x3E, 0, ONE, 16),
        fill(0x40, 0, TWO, 12),
    ];
    let engine = state(&commands.concat());
    let state = engine.state();
    assert_eq!(state.bone_matrix(7), [1.0; 12]);
    assert_eq!(state.bone_matrix(6), [0.0; 12]);
    assert_eq!(state.world_matrix(), [2.0; 12]);
    assert_eq!(state.view_matrix(), [0.5; 12]);
    assert_eq!(state.projection_matrix(), [1.0; 16]);
    assert_eq!(state.texture_matrix(), [2.0; 12]);
}

#[test]
fn the_geometry_has_weights_sides_and_patches() {
    let commands = [
        (0x2C, ONE),
        (0x33, TWO),
        (0x1D, 1),
        (0x9B, 1),
        (0x50, 1),
        (0x51, 1),
        (0x36, 0x0804),
        (0x37, 2),
        (0x38, 1),
        (0x26, 1),
    ];
    let engine = state(&commands);
    let state = engine.state();
    assert_eq!(state.morph_weights(), [1.0, 0., 0., 0., 0., 0., 0., 2.0]);
    assert_eq!(state.culling(), Some(1));
    assert!(state.has_smooth_shading() && state.has_reversed_normals());
    let patch = Patch {
        divisions: (4, 8),
        primitive: 2,
        front_face: 1,
        is_culled: true,
    };
    assert_eq!(state.patch(), patch);
}

#[test]
fn a_light_has_its_own_commands() {
    let engine = state(&[
        (0x17, 1),
        (0x19, 1),
        (0x60, 0x0201),
        (0x66, ONE),
        (0x67, TWO),
        (0x68, HALF),
        (0x72, HALF),
        (0x73, ONE),
        (0x74, TWO),
        (0x7E, ONE),
        (0x7F, HALF),
        (0x80, TWO),
        (0x88, TWO),
        (0x8C, HALF),
        (0x92, 0x01_0203),
        (0x93, 0x04_0506),
        (0x94, 0x07_0809),
    ]);
    let light = Light {
        is_on: true,
        kind: 2,
        components: 1,
        position: [1.0, 2.0, 0.5],
        direction: [0.5, 1.0, 2.0],
        attenuation: [1.0, 0.5, 2.0],
        spot_exponent: 2.0,
        spot_cutoff: 0.5,
        ambient: 0x01_0203,
        diffuse: 0x04_0506,
        specular: 0x07_0809,
    };
    assert!(engine.state().is_lighting_on());
    assert_eq!(engine.state().light(1), light);
    assert!(!engine.state().light(0).is_on);
}

#[test]
fn the_material_has_colors_and_a_power() {
    let engine = state(&[
        (0x53, 5),
        (0x54, 0x11_1111),
        (0x55, 0x22_2222),
        (0x56, 0x33_3333),
        (0x57, 0x44_4444),
        (0x58, 0x80),
        (0x5B, TWO),
        (0x5C, 0x55_5555),
        (0x5D, 0xFF),
        (0x5E, 1),
    ]);
    let material = Material {
        vertex_colors: 5,
        emissive: 0x11_1111,
        ambient: 0x8022_2222,
        diffuse: 0x33_3333,
        specular: 0x44_4444,
        specular_power: 2.0,
    };
    assert_eq!(engine.state().material(), material);
    assert_eq!(engine.state().ambient_light(), 0xFF55_5555);
    assert!(engine.state().has_separate_specular());
}

#[test]
fn a_texture_has_levels() {
    let commands = [(0xA1, 0x12_3450), (0xA9, 0x08_0100), (0xB9, 0x0709)];
    let level = TextureLevel {
        address: PhysAddr(0x0812_3450),
        stride: 256,
        width: 512,
        height: 128,
    };
    assert_eq!(state(&commands).state().texture_level(1), level);
}

#[test]
fn a_texture_has_a_mode() {
    let commands = [
        (0x1E, 1),
        (0xC2, 3 << 16 | 1 << 8 | 1),
        (0xC3, 5),
        (0xC6, 0x0104),
        (0xC7, 0x0100),
        (0xC8, 0xF0_0001),
        (0xC9, 0x01_0103),
        (0xCA, 0x12_3456),
        (0xD0, HALF),
    ];
    let texture = Texture {
        format: 5,
        is_swizzled: true,
        has_palette_for_each_level: true,
        last_level: 3,
        minify: 4,
        magnify: 1,
        is_clamped: (false, true),
        level_mode: 1,
        level_bias: -16,
        level_slope: 0.5,
        effect: 3,
        uses_alpha: true,
        doubles_color: true,
        environment_color: 0x12_3456,
    };
    assert_eq!(state(&commands).state().texture(), Some(texture));
    assert_eq!(state(&commands[1..]).state().texture(), None);
}

#[test]
fn texture_coordinates_and_palettes_have_their_own_state() {
    let engine = state(&[
        (0xC0, 0x0201),
        (0xC1, 0x0302),
        (0x48, ONE),
        (0x49, TWO),
        (0x4A, HALF),
        (0x4B, ONE),
        (0xB0, 0x40_0010),
        (0xB1, 0x08_0000),
        (0xC5, 2 << 16 | 0xFF << 8 | 3 << 2 | 3),
    ]);
    let mapping = TextureMapping {
        mode: 1,
        projection: 2,
        lights: (2, 3),
        scale: (1.0, 2.0),
        offset: (0.5, 1.0),
    };
    let palette = Palette {
        address: PhysAddr(0x0840_0010),
        format: PixelFormat::Rgba8888,
        shift: 3,
        mask: 0xFF,
        start: 32,
    };
    assert_eq!(engine.state().texture_mapping(), mapping);
    assert_eq!(engine.state().palette(), palette);
}

#[test]
fn each_pixel_test_has_a_switch() {
    let commands = [
        (0xDB, 0xFF_8006),
        (0xDC, 0x0F_0102),
        (0xDD, 0x02_0301),
        (0xDE, 7),
        (0xD8, 3),
        (0xD9, 0x12_3456),
        (0xDA, 0xFF_FFFF),
        (0x22, 1),
        (0x23, 1),
        (0x24, 1),
        (0x27, 1),
    ];
    let test = |comparison, reference, mask| {
        Some(Test {
            comparison,
            reference,
            mask,
        })
    };
    let on = state(&commands);
    let on = on.state();
    assert_eq!(on.alpha_test(), test(Comparison::Greater, 0x80, 0xFF));
    assert_eq!(on.stencil_test(), test(Comparison::Equal, 1, 0x0F));
    assert_eq!(on.stencil_operations(), [1, 3, 2]);
    assert_eq!(on.depth_test(), Some(Comparison::GreaterOrEqual));
    let color = test(Comparison::NotEqual, 0x12_3456, 0xFF_FFFF);
    assert_eq!(on.color_test(), color);

    let off = state(&commands[..7]);
    let off = off.state();
    assert_eq!((off.alpha_test(), off.stencil_test()), (None, None));
    assert_eq!((off.depth_test(), off.color_test()), (None, None));
}

#[test]
fn blending_and_fog_have_a_switch() {
    let commands = [
        (0xDF, 0x01A2),
        (0xE0, 0x11_1111),
        (0xE1, 0x22_2222),
        (0xCD, TWO),
        (0xCE, HALF),
        (0xCF, 0x33_3333),
        (0xE6, 6),
        (0x1F, 1),
        (0x21, 1),
        (0x28, 1),
    ];
    let blend = Blend {
        source: 2,
        destination: 10,
        operation: 1,
        fixed_source: 0x11_1111,
        fixed_destination: 0x22_2222,
    };
    let fog = Fog {
        end: 2.0,
        slope: 0.5,
        color: 0x33_3333,
    };
    let on = state(&commands);
    assert_eq!(on.state().blend(), Some(blend));
    assert_eq!(on.state().fog(), Some(fog));
    assert_eq!(on.state().logic_operation(), Some(6));

    let off = state(&commands[..7]);
    assert_eq!((off.state().blend(), off.state().fog()), (None, None));
    assert_eq!(off.state().logic_operation(), None);
}

#[test]
fn masks_stop_writes() {
    let commands = [(0xE8, 0x12_3456), (0xE9, 0xFF), (0xE7, 1), (0x25, 1)];
    let engine = state(&commands);
    assert_eq!(engine.state().write_mask(), 0xFF12_3456);
    assert!(!engine.state().writes_depth());
    assert!(engine.state().has_smooth_edges());
}

#[test]
fn the_dither_values_have_a_sign() {
    let commands = [(0xE2, 0x7F80), (0xE5, 0x0001), (0x20, 1)];
    let rows = [[0, -8, -1, 7], [0; 4], [0; 4], [1, 0, 0, 0]];
    assert_eq!(state(&commands).state().dither(), Some(rows));
    assert_eq!(state(&commands[..2]).state().dither(), None);
}

#[test]
fn the_clear_mode_selects_the_buffers() {
    let clear = Clear {
        color: true,
        alpha: false,
        depth: true,
    };
    assert_eq!(state(&[(0xD3, 0x0501)]).state().clear(), Some(clear));
    assert_eq!(state(&[(0xD3, 0x0500)]).state().clear(), None);
}

#[test]
fn a_copy_has_two_areas() {
    let engine = state(&[
        (0xB2, 0x40_0000),
        (0xB3, 0x08_0200),
        (0xB4, 0x08_8000),
        (0xB5, 0x04_0100),
        (0xEB, pair(1, 2)),
        (0xEC, pair(3, 4)),
        (0xEE, pair(479, 271)),
    ]);
    let area = |address, stride, x, y| CopyArea {
        address: PhysAddr(address),
        stride,
        x,
        y,
    };
    let copy = Copy {
        source: area(0x0840_0000, 512, 1, 2),
        destination: area(0x0408_8000, 256, 3, 4),
        width: 480,
        height: 272,
    };
    assert_eq!(engine.state().copy(), copy);
}
