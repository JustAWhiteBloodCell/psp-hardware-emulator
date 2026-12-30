//! A shape with an alpha of 255 covers the old colors, so its blending needs no copy of them.
//! See docs/design.md#old-colors

use crate::{
    bench::{
        Bench, LINE_STRIP, LINES, POINTS, RECTANGLES, SIDE, TARGET, TRIANGLE_FAN, TRIANGLE_STRIP,
        TRIANGLES,
    },
    geometry::Vertex,
    light::lights,
    model::{
        Random, THROUGH_TYPE, TYPE_WITH_NORMAL, VERTEX_TYPE, VERTICES, assert_same, deep_bench,
        draw, gradient, identity,
    },
    software_gpu,
    surfaces::net,
    transformation::random_view,
};
use sdl3::gpu::Device;

const BLENDING: [u32; 2] = [0x2100_0001, 0xDF00_0032];
const NO_BLENDING: [u32; 1] = [0x2100_0000];
const MODULATE_WITH_ALPHA: u32 = 0xC900_0100;
const FULL_ALPHA: [u32; 2] = [0x5800_00FF, 0x5D00_00FF];
const SHAPES: [u32; 7] = [
    POINTS,
    LINES,
    LINE_STRIP,
    TRIANGLES,
    TRIANGLE_STRIP,
    TRIANGLE_FAN,
    RECTANGLES,
];

fn opaque_vertices(random: &mut Random) -> Vec<Vertex> {
    let vertices = (0..36).map(|_| {
        let mut vertex = random.vertex(1.5);
        vertex.normal = std::array::from_fn(|_| random.float(1.0));
        vertex.color[3] = 0xFF;
        vertex
    });
    vertices.collect()
}

/// The copied pixels and the waits.
fn costs(bench: &Bench) -> (u64, u64) {
    let renderer = bench.renderer.borrow();
    (renderer.copied_pixels(), renderer.waits())
}

/// The same draw without blending gives the expected pixels.
#[test]
fn an_opaque_draw_covers_the_old_colors() {
    software_gpu::run("opaque::an_opaque_draw_covers_the_old_colors", |device| {
        for seed in 0..70 {
            let mut random = Random(seed + 1);
            let shape = SHAPES[seed as usize % SHAPES.len()];
            let has_light = random.below(2) == 1;
            let has_texture = random.below(2) == 1;
            let mut settings = random_view(&mut random);
            // The number of bits of the color buffer, dithering, smooth colors and the depth clamp.
            settings.extend([
                0xD200_0000 | random.below(4),
                0x2000_0000 | random.below(2),
                0xE200_0F81,
                0x5000_0000 | random.below(2),
                0x1C00_0000 | random.below(2),
            ]);
            if has_light {
                settings.extend(lights(&mut random));
                settings.extend(FULL_ALPHA);
                settings.push(TYPE_WITH_NORMAL);
            }
            let vertices = opaque_vertices(&mut random);
            let picture = |blending: &[u32]| {
                let mut bench = deep_bench(device);
                let mut commands = [&settings[..], blending].concat();
                if has_texture {
                    commands.extend(gradient(&mut bench));
                    // The linear filter.
                    commands.extend([MODULATE_WITH_ALPHA, 0xC600_0101]);
                }
                draw(&mut bench, &commands, &vertices, shape | 36);
                bench
            };
            let name = format!("{seed}: {shape:#x}, {has_light}, {has_texture}");
            let blended = picture(&BLENDING);
            assert_same(&name, &blended, &picture(&NO_BLENDING), 0);
            assert_eq!(costs(&blended), (0, 0), "{name}");
        }
    });
}

/// Tells if a draw needs a copy. The function changes its vertices.
fn copies(device: &Device, shape: u32, commands: &[u32], change: impl Fn(&mut [Vertex])) -> bool {
    let mut random = Random(4);
    let mut bench = deep_bench(device);
    bench.run(&identity()).unwrap();
    let mut vertices = opaque_vertices(&mut random);
    change(&mut vertices);
    let texture = gradient(&mut bench);
    let commands = [&texture[..], &[MODULATE_WITH_ALPHA], &BLENDING, commands].concat();
    draw(&mut bench, &commands, &vertices, shape | 36);
    costs(&bench).0 != 0
}

#[test]
fn only_an_opaque_draw_needs_no_copy() {
    software_gpu::run("opaque::only_an_opaque_draw_needs_no_copy", |device| {
        let light = [0x1700_0001, 0x5300_0000, TYPE_WITH_NORMAL];
        let light = |alpha: [u32; 2]| [&light[..], &alpha].concat();
        let cases: [(&str, Vec<u32>, bool); 11] = [
            ("opaque", vec![], false),
            ("light", light(FULL_ALPHA), false),
            ("the material", light([0x5800_00FE, 0x5D00_00FF]), true),
            ("the ambient light", light([0x5800_00FF, 0x5D00_00FE]), true),
            ("other source factor", vec![0xDF00_0033], true),
            ("other target factor", vec![0xDF00_0022], true),
            ("subtraction", vec![0xDF00_0132], true),
            ("stencil", vec![0x2400_0001, 0xDCFF_0001], true),
            ("mask", vec![0xE80F_3355], true),
            ("XOR", vec![0x2800_0001, 0xE600_0006], true),
            ("no texture", vec![0x1E00_0000], false),
        ];
        for (name, commands, expected) in cases {
            assert_eq!(
                copies(device, TRIANGLES, &commands, |_| ()),
                expected,
                "{name}"
            );
        }
        let last = |vertices: &mut [Vertex]| vertices[35].color[3] = 0xFE;
        assert!(
            copies(device, TRIANGLES, &[], last),
            "the alpha of one vertex"
        );
        // The material gives the alpha, and not the vertex.
        assert!(
            !copies(device, TRIANGLES, &light(FULL_ALPHA), last),
            "the material"
        );
        // The GE calculates the alpha of a smooth line.
        let smooth_lines = [0x1E00_0000, 0x2500_0001];
        assert!(copies(device, LINES, &smooth_lines, |_| ()), "smooth lines");
    });
}

/// One texel is not opaque, but only some effects use its alpha.
#[test]
fn the_alpha_of_each_texel_counts() {
    software_gpu::run("opaque::the_alpha_of_each_texel_counts", |device| {
        let effects = [
            (0xC900_0100, true),
            (0xC900_0000, false),
            (0xC900_0101, false),
            (0xC900_0102, true),
            (0xC900_0103, true),
            (0xC900_0104, true),
        ];
        for (effect, expected) in effects {
            let mut random = Random(4);
            let mut bench = deep_bench(device);
            let texture = gradient(&mut bench);
            bench.store(0x0830_0000 + (128 * 128 - 1) * 4, &[0xFE00_0000]);
            let vertices = opaque_vertices(&mut random);
            let commands = [&texture[..], &[effect], &BLENDING].concat();
            bench.run(&identity()).unwrap();
            draw(&mut bench, &commands, &vertices, TRIANGLES | 36);
            assert_eq!(costs(&bench).0 != 0, expected, "{effect:#x}");
        }
    });
}

/// We did not examine if the colors between the points of a surface keep an alpha of 255.
#[test]
fn a_surface_needs_its_copy() {
    software_gpu::run("opaque::a_surface_needs_its_copy", |device| {
        let mut bench = deep_bench(device);
        bench.run(&identity()).unwrap();
        let mut vertices = net(&mut Random(4), (7, 4));
        for vertex in &mut vertices {
            vertex.color[3] = 0xFF;
        }
        let commands = [&BLENDING[..], &[VERTEX_TYPE, 0x3600_0303]].concat();
        draw(&mut bench, &commands, &vertices, 0x0500_0407);
        assert_ne!(costs(&bench).0, 0);
    });
}

/// Each pixel of the buffer has a different old color, and its alpha is different too.
#[test]
fn each_pair_of_an_old_and_a_new_color_gives_the_new_one() {
    software_gpu::run(
        "opaque::each_pair_of_an_old_and_a_new_color_gives_the_new_one",
        |device| {
            let old: Vec<u32> = (0..SIDE * SIDE)
                .map(|value| {
                    u32::from_le_bytes([value as u8, !value as u8, value as u8, value as u8])
                })
                .collect();
            let mut bench = Bench::new(device);
            bench.run(&BLENDING).unwrap();
            for new in 0..=255_u8 {
                bench.store(TARGET, &old);
                let color = u32::from_le_bytes([new, new, !new, 0xFF]);
                let side = SIDE as i16;
                bench
                    .draw(&[], RECTANGLES, &[(0, 0, color), (side, side, color)])
                    .unwrap();
                bench.assert_pixels(&format!("{new}"), |x, y| {
                    color & 0xFF_FFFF | (y * SIDE + x) << 24
                });
            }
            assert_eq!(costs(&bench), (0, 0));
        },
    );
}

/// Each pixel passes this stencil test and keeps its value, but the shader needs the old colors.
const NEEDS_COPY: [u32; 3] = [0x2400_0001, 0xDC00_0001, 0xDD00_0000];

/// The alpha of the memory is the stencil value.
#[test]
fn an_opaque_draw_keeps_the_stencil_values() {
    software_gpu::run(
        "opaque::an_opaque_draw_keeps_the_stencil_values",
        |device| {
            for format in 0..4 {
                let picture = |commands: &[u32]| {
                    let mut random = Random(9);
                    let mut bench = deep_bench(device);
                    bench.run(&[0xD200_0000 | format]).unwrap();
                    let old: Vec<u32> = (0..SIDE * SIDE).map(|_| random.next()).collect();
                    bench.store(TARGET, &old);
                    let color = 0xFF35_A1C7;
                    let commands = [&BLENDING[..], commands].concat();
                    bench
                        .draw(&commands, RECTANGLES, &[(2, 1, color), (14, 15, color)])
                        .unwrap();
                    bench
                };
                let [drawn, expected] = [&[][..], &NEEDS_COPY].map(picture);
                assert_same(&format!("format {format}"), &drawn, &expected, 0);
                assert_eq!(costs(&drawn).0, 0, "format {format}");
                assert_ne!(costs(&expected).0, 0, "format {format}");
            }
        },
    );
}

/// A vertex without a color has the ambient color of the material, with its alpha.
#[test]
fn the_material_gives_the_alpha_of_vertices_without_a_color() {
    software_gpu::run(
        "opaque::the_material_gives_the_alpha_of_vertices_without_a_color",
        |device| {
            let light = |vertex_colors: u32| vec![0x1700_0001, 0x5300_0000 | vertex_colors];
            // The settings, the alpha of the material and of the ambient light.
            let cases = [
                (vec![], 0xFF, 0x00, false),
                (vec![], 0xFE, 0xFF, true),
                (light(0), 0xFF, 0xFF, false),
                (light(0), 0xFE, 0xFF, true),
                (light(0), 0xFF, 0xFE, true),
                (light(7), 0xFF, 0xFF, false),
                (light(7), 0xFE, 0xFF, true),
                (light(7), 0xFF, 0xFE, true),
            ];
            for (light, material, ambient, expected) in cases {
                let picture = |commands: &[u32]| {
                    let mut random = Random(11);
                    let mut bench = deep_bench(device);
                    let words: Vec<u32> = (0..36)
                        .flat_map(|_| {
                            let position = [(); 3].map(|()| random.float(1.0).to_bits());
                            [&[0; 2][..], &position].concat()
                        })
                        .collect();
                    bench.store(VERTICES, &words);
                    let settings = [
                        // Texture coordinates and a position, but no color.
                        0x1200_0183,
                        0x55C0_8040,
                        0x5800_0000 | material,
                        0x5CFF_FFFF,
                        0x5D00_0000 | ambient,
                    ];
                    let draw = [0x1008_0000, 0x0120_0000, TRIANGLES | 36];
                    let view = identity();
                    let all = [&view[..], &settings, &light, &BLENDING, commands, &draw];
                    bench.run(&all.concat()).unwrap();
                    bench
                };
                let name = format!("{light:x?}, {material:#x}, {ambient:#x}");
                let [drawn, full] = [&[][..], &NEEDS_COPY].map(picture);
                assert_same(&name, &drawn, &full, 0);
                assert_eq!(costs(&drawn).0 != 0, expected, "{name}");
            }
        },
    );
}

/// Light has an effect only on a model. Through mode and a single vertex keep their own alpha.
#[test]
fn a_shape_without_light_keeps_its_own_alpha() {
    software_gpu::run(
        "opaque::a_shape_without_light_keeps_its_own_alpha",
        |device| {
            let light = |vertex_colors: u32| {
                [&[0x1700_0001, 0x5300_0000 | vertex_colors][..], &FULL_ALPHA].concat()
            };
            let last = |vertices: &mut [Vertex]| vertices[35].color[3] = 0xFE;
            let through = [&light(0)[..], &[THROUGH_TYPE]].concat();
            assert!(copies(device, TRIANGLES, &through, last), "through mode");
            let colors = [&light(1)[..], &[TYPE_WITH_NORMAL]].concat();
            assert!(copies(device, TRIANGLES, &colors, last), "vertex colors");
            // The screen offset gives the vertices without through mode the same place.
            let modes = [
                &[THROUGH_TYPE][..],
                &[VERTEX_TYPE, 0x4C00_8000, 0x4D00_8000],
            ];
            for mode in modes {
                for (alpha, expected) in [(0xFF, false), (0xFE, true)] {
                    let mut bench = deep_bench(device);
                    // A rectangle: the first corner, and then the second one.
                    let corners = [
                        0xF000_8000,
                        0xF100_8000,
                        0xF700_0600 | alpha,
                        0xF000_8100,
                        0xF100_8100,
                        0xF700_0700 | alpha,
                    ];
                    let commands = [&light(0)[..], &BLENDING, mode, &corners].concat();
                    bench.run(&commands).unwrap();
                    let name = format!("a single vertex, {mode:x?}, {alpha:#x}");
                    assert_eq!(costs(&bench).0 != 0, expected, "{name}");
                }
            }
        },
    );
}

#[test]
fn the_alpha_of_each_level_counts() {
    software_gpu::run("opaque::the_alpha_of_each_level_counts", |device| {
        const LEVEL_1: u32 = 0x0831_0000;
        // The filter for a smaller picture uses the levels.
        let level = [
            0xC201_0000,
            0xA131_0000,
            0xA908_0040,
            0xB900_0606,
            0xC600_0004,
        ];
        for (texel, expected) in [(0xFF00_0000, false), (0xFE00_0000, true)] {
            let mut bench = deep_bench(device);
            bench.run(&identity()).unwrap();
            let texture = gradient(&mut bench);
            bench.store(LEVEL_1, &[0xFF00_0000; 64 * 64]);
            bench.store(LEVEL_1 + (64 * 64 - 1) * 4, &[texel]);
            let vertices = opaque_vertices(&mut Random(4));
            let commands = [&texture[..], &level, &[MODULATE_WITH_ALPHA], &BLENDING].concat();
            draw(&mut bench, &commands, &vertices, TRIANGLES | 36);
            assert_eq!(costs(&bench).0 != 0, expected, "{texel:#x}");
        }
    });
}
