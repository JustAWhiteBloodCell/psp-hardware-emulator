use crate::{
    bench::{Bench, FORMAT_8888, OLD, SMOOTH, TRIANGLE_FAN, TRIANGLE_STRIP, TRIANGLES},
    geometry::{Vertex, transform},
    model::{
        DEPTH_CLAMP, PROJECTION, Random, TYPE_WITH_NORMAL, VIEW, VIEWPORT, WORLD, assert_same,
        deep_bench, draw, draw_reference, environment, fit, float, identity, matrix,
    },
    software_gpu,
};
use sdl3::gpu::Device;

const TEXTURE: u32 = 0x0803_0000;

/// Draws the vertices as single triangles, and compares them with the reference.
pub fn compare(device: &Device, name: &str, commands: &[u32], vertices: &[Vertex], tolerance: u8) {
    let mut bench = deep_bench(device);
    let count = vertices.len() as u32;
    draw(&mut bench, commands, vertices, TRIANGLES | count);
    let expected = draw_reference(device, commands, |state| {
        let triangles = vertices.as_chunks().0.iter();
        triangles
            .map(|corners: &[Vertex; 3]| corners.each_ref().map(|v| transform(v, state)))
            .collect()
    });
    assert_same(name, &bench, &expected, tolerance);
}

/// All matrices are different from the identity, and W changes with the position.
pub fn random_view(random: &mut Random) -> Vec<u32> {
    let mut near = |first: &[f32], change: f32| -> Vec<f32> {
        let values = first.iter();
        values
            .map(|value| fit(value + random.float(change)))
            .collect()
    };
    let turn = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
    let projection = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 2.0,
    ];
    [
        identity(),
        matrix(WORLD, &near(&turn, 0.5)),
        matrix(VIEW, &near(&turn, 0.5)),
        matrix(PROJECTION, &near(&projection, 0.5)),
    ]
    .concat()
}

/// The pixels are identical, because the shader does the same steps as the reference.
#[test]
fn triangles_have_the_pixels_of_the_reference() {
    software_gpu::run(
        "transformation::triangles_have_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=40 {
                let mut random = Random(seed);
                let mut commands = random_view(&mut random);
                commands.extend([
                    DEPTH_CLAMP & !1 | (seed % 2),
                    0x1D00_0000 | (seed / 2 % 2), // culling
                    0x9B00_0000 | (seed / 4 % 2),
                ]);
                let vertices: Vec<Vertex> = (0..60).map(|_| random.vertex(1.5)).collect();
                compare(device, &format!("seed {seed}"), &commands, &vertices, 0);
            }
        },
    );
}

#[test]
fn smooth_colors_are_the_colors_of_the_reference() {
    software_gpu::run(
        "transformation::smooth_colors_are_the_colors_of_the_reference",
        |device| {
            for seed in 1..=20 {
                let mut random = Random(seed);
                let mut commands = random_view(&mut random);
                commands.extend([DEPTH_CLAMP, SMOOTH]);
                let vertices: Vec<Vertex> = (0..12).map(|_| random.vertex(1.5)).collect();
                // Through mode has only whole numbers for the colors of the clipped corners.
                compare(device, &format!("seed {seed}"), &commands, &vertices, 1);
            }
        },
    );
}

#[test]
fn unusual_positions_follow_the_reference() {
    software_gpu::run(
        "transformation::unusual_positions_follow_the_reference",
        |device| {
            // W is the Z of the vertex, so it can be 0 or negative.
            let projection = [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 0.0, 0.0, -0.25, 0.0,
            ];
            let perspective = matrix(PROJECTION, &projection);
            let viewports = [
                vec![],
                (0..3).map(|axis| float(VIEWPORT + axis, 0.0)).collect(),
                (0..3).map(|axis| float(VIEWPORT + axis, -8.0)).collect(),
            ];
            let special = [
                0.0, 1.0, -1.0, 0.25, 1e-30, 1e30, -1e30, 255.75, -256.0, 0.5,
            ];
            for seed in 1..=60 {
                let mut random = Random(seed);
                let commands = [
                    identity(),
                    perspective.clone(),
                    viewports[seed as usize % 3].clone(),
                    vec![DEPTH_CLAMP & !1 | (seed / 3 % 2)],
                ]
                .concat();
                let vertices: Vec<Vertex> = (0..60)
                    .map(|_| {
                        let mut vertex = random.vertex(1.0);
                        let axis = random.below(3) as usize;
                        if random.below(2) == 0 {
                            vertex.position[axis] = special[random.below(10) as usize];
                        }
                        vertex
                    })
                    .collect();
                compare(device, &format!("seed {seed}"), &commands, &vertices, 0);
            }
        },
    );
}

/// The last bits of a position are lost beside a large translation, and this moves pixels.
#[test]
fn large_translations_have_the_pixels_of_the_reference() {
    software_gpu::run(
        "transformation::large_translations_have_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=40 {
                let mut random = Random(seed);
                let mut near = |change: f32| {
                    let turn = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
                    turn.map(|value| fit(value + random.float(change)))
                };
                let (world, view) = (near(0.2), near(0.2));
                let away = [(); 3].map(|()| random.float(900.0));
                // The view moves the vertices back to the center.
                let back = [0, 1, 2].map(|row| {
                    let parts = (0..3).map(|column| view[column * 3 + row] * away[column]);
                    fit(random.float(0.5) - parts.sum::<f32>())
                });
                let commands = [
                    random_view(&mut random),
                    matrix(WORLD, &[&world[..], &away].concat()),
                    matrix(VIEW, &[&view[..], &back].concat()),
                ]
                .concat();
                let vertices: Vec<Vertex> = (0..30).map(|_| random.vertex(1.5)).collect();
                compare(device, &format!("seed {seed}"), &commands, &vertices, 0);
            }
        },
    );
}

/// With the usual center of 2048, a position has no bits below 1/16 pixel. Here it has more bits.
#[test]
fn positions_near_a_small_center_have_the_pixels_of_the_reference() {
    software_gpu::run(
        "transformation::positions_near_a_small_center_have_the_pixels_of_the_reference",
        |device| {
            let center = [8.0, 8.0].into_iter().zip(VIEWPORT + 3..);
            let center = center.map(|(center, at)| float(at, center));
            let viewport: Vec<u32> = center.chain([0x4C00_0000, 0x4D00_0000]).collect();
            for seed in 1..=20 {
                let mut random = Random(seed);
                let commands = [&identity()[..], &viewport].concat();
                let vertices: Vec<Vertex> = (0..60).map(|_| random.vertex(1.0)).collect();
                compare(device, &format!("seed {seed}"), &commands, &vertices, 0);
            }
        },
    );
}

/// One or two vertices are before the near plane. Black and white show the rounding of the new
/// colors.
#[test]
fn a_cut_triangle_has_the_colors_of_the_reference() {
    software_gpu::run(
        "transformation::a_cut_triangle_has_the_colors_of_the_reference",
        |device| {
            for seed in 1..=60 {
                let mut random = Random(seed);
                let mut corners = large_triangle(0.0);
                for (index, vertex) in corners.iter_mut().enumerate() {
                    let is_outside = (seed % 6 + 1) >> index & 1 != 0;
                    vertex.position[2] = if is_outside { -2.5 } else { 0.0 } + random.float(1.0);
                    vertex.color = if is_outside { [0; 4] } else { [255; 4] };
                }
                let commands = [&identity()[..], &[DEPTH_CLAMP, FORMAT_8888, SMOOTH]].concat();
                compare(device, &format!("seed {seed}"), &commands, &corners, 0);
            }
        },
    );
}

/// The viewport is a small part of the picture, so a shape outside the limits could be visible.
#[test]
fn the_limits_of_a_shape_follow_the_reference() {
    software_gpu::run(
        "transformation::the_limits_of_a_shape_follow_the_reference",
        |device| {
            let sizes = [3.0, -3.0, 8192.0];
            let viewport = (VIEWPORT..).zip(sizes).map(|(at, size)| float(at, size));
            let viewport: Vec<u32> = viewport.collect();
            for seed in 1..=60 {
                let mut random = Random(seed);
                let clamp = DEPTH_CLAMP & !1 | (seed % 2);
                let commands = [&identity()[..], &viewport, &[clamp]].concat();
                let vertices: Vec<Vertex> = (0..12).map(|_| random.vertex(2.5)).collect();
                compare(device, &format!("seed {seed}"), &commands, &vertices, 0);
            }
        },
    );
}

#[test]
fn a_strip_and_a_fan_have_the_colors_of_through_mode() {
    software_gpu::run(
        "transformation::a_strip_and_a_fan_have_the_colors_of_through_mode",
        |device| {
            let corners = [(0, 0, 1), (0, 8, 2), (8, 0, 3), (8, 8, 4), (15, 2, 5)];
            let vertices = corners.map(|(x, y, color): (i16, i16, u32)| Vertex {
                position: [x, y, 0].map(|at| f32::from(at) / 8.0 - 1.0),
                color: color.to_le_bytes(),
                ..Vertex::default()
            });
            for primitive in [TRIANGLE_STRIP, TRIANGLE_FAN] {
                for culling in [0x1D00_0000, 0x1D00_0001] {
                    let mut model = Bench::new(device);
                    let commands = [&identity()[..], &[culling]].concat();
                    draw(&mut model, &commands, &vertices, primitive | 5);
                    let mut flat = Bench::new(device);
                    flat.draw(&[culling], primitive, &corners).unwrap();
                    model.assert_pixels("a strip or a fan", |x, y| flat.pixel(x, y));
                }
            }
        },
    );
}

/// A triangle that covers the full buffer.
pub fn large_triangle(z: f32) -> [Vertex; 3] {
    [[-1.0, -1.0], [3.0, -1.0], [-1.0, 3.0]].map(|[x, y]| Vertex {
        position: [x, y, z],
        texture: [x / 2.0 + 0.5, y / 2.0 + 0.5],
        color: [255; 4],
        ..Vertex::default()
    })
}

#[test]
fn the_depth_range_limits_the_pixels() {
    software_gpu::run(
        "transformation::the_depth_range_limits_the_pixels",
        |device| {
            // The depth is 0.5 * 32767 + 32767, without the fraction.
            let depth = 49150;
            for (minimum, maximum, is_drawn) in [
                (depth, depth, true),
                (0, depth, true),
                (0, depth - 1, false),
                (depth, 0xFFFF, true),
                (depth + 1, 0xFFFF, false),
            ] {
                let mut bench = Bench::new(device);
                let limits = [0xD600_0000 | minimum, 0xD700_0000 | maximum];
                let commands = [&identity()[..], &limits].concat();
                draw(&mut bench, &commands, &large_triangle(0.5), TRIANGLES | 3);
                let color = if is_drawn { OLD | 0xFF_FFFF } else { OLD };
                bench.assert_pixels(&format!("{minimum} to {maximum}"), |_, _| color);
            }
        },
    );
}

/// The red of each texel is its column, and its green is the line.
pub fn textured(bench: &mut Bench) -> Vec<u32> {
    let texels: Vec<u32> = (0..256).map(|at| (at % 16) | ((at / 16) << 8)).collect();
    bench.store(TEXTURE, &texels);
    vec![
        0x1E00_0001,
        0xA000_0000 | TEXTURE & 0xFF_FFFF,
        0xA808_0010,
        0xB800_0404,
        0xC300_0003,
        0xC900_0003,
    ]
}

/// U starts at -2.875 / 16 texel and grows by 1/64 texel for each pixel. Texel -1 is texel 15.
#[test]
fn a_texel_coordinate_loses_its_small_bits_toward_0() {
    software_gpu::run(
        "transformation::a_texel_coordinate_loses_its_small_bits_toward_0",
        |device| {
            for is_linear in [0, 1] {
                let mut bench = Bench::new(device);
                let change = [
                    0xC600_0000 | is_linear << 8 | is_linear,
                    float(0x48, 1.0 / 64.0),
                    float(0x49, 0.0),
                    float(0x4A, -3.0 / 256.0),
                    float(0x4B, 0.53125),
                ];
                let commands = [&identity()[..], &textured(&mut bench), &change].concat();
                draw(&mut bench, &commands, &large_triangle(0.0), TRIANGLES | 3);
                bench.assert_pixels(&format!("linear {is_linear}"), |x, _| {
                    let sixteenths = ((f64::from(x) + 0.5) / 4.0 - 3.0) as i32;
                    let red = match (is_linear, sixteenths) {
                        (0, ..0) => 15,
                        (0, _) => 0,
                        // The center of texel 0 is at 8 / 16.
                        (_, at) => 15 * (8 - at) / 16,
                    };
                    OLD & 0xFF00_0000 | red as u32 | 8 << 8
                });
            }
        },
    );
}

#[test]
fn texture_coordinates_have_a_scale_and_an_offset() {
    software_gpu::run(
        "transformation::texture_coordinates_have_a_scale_and_an_offset",
        |device| {
            let mut bench = Bench::new(device);
            let change = [
                float(0x48, 0.5),
                float(0x49, 2.0),
                float(0x4A, 0.25),
                float(0x4B, 0.0),
            ];
            let commands = [&identity()[..], &textured(&mut bench), &change].concat();
            draw(&mut bench, &commands, &large_triangle(0.0), TRIANGLES | 3);
            bench.assert_pixels("scale and offset", |x, y| {
                let (u, v) = (u32::midpoint(x, 8), (y * 2 + 1) % 16);
                OLD & 0xFF00_0000 | u | v << 8
            });
        },
    );
}

#[test]
fn a_texture_has_the_correct_perspective() {
    software_gpu::run(
        "transformation::a_texture_has_the_correct_perspective",
        |device| {
            let mut bench = Bench::new(device);
            // W is 1 + Z, and Z does not change the depth.
            let projection = [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0,
            ];
            // On the screen, W is 1 on the left side, and it is 4 at the corner on the right.
            let vertices = large_triangle(0.0).map(|vertex| {
                let [x, y, _] = vertex.position;
                let w = if x < 0.0 { 1.0 } else { 4.0 };
                Vertex {
                    position: [x * w, y * w, w - 1.0],
                    ..vertex
                }
            });
            let texture = textured(&mut bench);
            let commands = [identity(), matrix(PROJECTION, &projection), texture].concat();
            draw(&mut bench, &commands, &vertices, TRIANGLES | 3);
            bench.assert_pixels("perspective", |x, y| {
                // The part of the way to each of the two far corners. Their coordinate is 2.
                let [right, down] = [x, y].map(|at| (f64::from(at) + 0.5) / 32.0);
                let inverse_w = 1.0 - right + right / 4.0;
                let coordinates = [right / 4.0, down].map(|part| 2.0 * part / inverse_w);
                let [column, line] = coordinates.map(|part| (part * 16.0) as u32 % 16);
                OLD & 0xFF00_0000 | column | line << 8
            });
        },
    );
}

#[test]
fn an_environment_texture_has_the_pixels_of_the_reference() {
    software_gpu::run(
        "transformation::an_environment_texture_has_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=40 {
                let mut random = Random(seed);
                let mut bench = deep_bench(device);
                let environment = environment(&mut bench, &mut random);
                let commands = [&identity()[..], &[TYPE_WITH_NORMAL], &environment].concat();
                let mut vertices: Vec<Vertex> = (0..12).map(|_| random.vertex(1.5)).collect();
                for vertex in &mut vertices {
                    vertex.normal = std::array::from_fn(|_| random.float(1.0));
                }
                // A normal with the length 0.
                vertices[0].normal = [0.0; 3];
                draw(&mut bench, &commands, &vertices, TRIANGLES | 12);
                let expected = draw_reference(device, &commands, |state| {
                    let triangles = vertices.as_chunks().0.iter();
                    triangles
                        .map(|corners: &[Vertex; 3]| {
                            corners.each_ref().map(|v| transform(v, state))
                        })
                        .collect()
                });
                // The two draws round in different ways at the edge of a texel.
                assert_same(&format!("seed {seed}"), &bench, &expected, 1);
            }
        },
    );
}
