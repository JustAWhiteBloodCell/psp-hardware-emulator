use crate::{
    bench::{Bench, LINES, OLD, POINTS, TRIANGLES, drawn},
    geometry::{
        Vertex, line, point, surface_lines, surface_points, surface_triangles,
        transform_after_bones,
    },
    light::lights,
    model::{
        DEPTH_CLAMP, Random, THROUGH_TYPE, TYPE_WITH_NORMAL, VERTEX_TYPE, VERTICES, assert_same,
        deep_bench, draw, draw_flat, draw_reference, environment, float, gradient, identity, words,
    },
    smooth_lines::{SHOW_ALPHA, SMOOTH_LINES},
    software_gpu,
    transformation::random_view,
};
use psp_core::{
    fault::Fault,
    graphics_engine::renderer::{Surface, SurfaceKind},
};
use sdl3::gpu::Device;

const BEZIER: u32 = 0x0500_0000;
const SPLINE: u32 = 0x0600_0000;
const DIVISIONS: u32 = 0x3600_0000;

/// A net of points over the full buffer, with small changes.
pub fn net(random: &mut Random, (columns, rows): (u32, u32)) -> Vec<Vertex> {
    let part = |at: u32, count: u32| f32::from(at as u16) / f32::from(count as u16 - 1) * 2.0 - 1.0;
    let points = (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row)));
    points
        .map(|(column, row)| {
            let mut vertex = random.vertex(0.6);
            vertex.position[0] += part(column, columns);
            vertex.position[1] += part(row, rows);
            vertex
        })
        .collect()
}

pub fn compare(device: &Device, name: &str, commands: &[u32], surface: Surface, points: &[Vertex]) {
    let mut bench = deep_bench(device);
    let expected = draw_both(&mut bench, device, commands, surface, points);
    assert_same(name, &bench, &expected, 0);
}

fn command(surface: Surface) -> u32 {
    let (columns, rows) = surface.points;
    let kind = match surface.kind {
        SurfaceKind::Bezier => BEZIER,
        SurfaceKind::Spline { edges: (u, v) } => SPLINE | u << 16 | v << 18,
    };
    kind | rows << 8 | columns
}

/// Draws the surface in the bench, and gives the bench of the reference.
fn draw_both(
    bench: &mut Bench,
    device: &Device,
    commands: &[u32],
    surface: Surface,
    points: &[Vertex],
) -> Bench {
    draw(bench, commands, points, command(surface));
    draw_reference(device, commands, |state| {
        let triangles = surface_triangles(&surface, points, state);
        let triangles = triangles.iter();
        triangles
            .map(|corners| corners.each_ref().map(|v| transform_after_bones(v, state)))
            .collect()
    })
}

#[test]
fn a_surface_has_the_pixels_of_the_reference() {
    software_gpu::run(
        "surfaces::a_surface_has_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=48 {
                let mut random = Random(seed);
                let edges = (seed % 4, seed / 4 % 4);
                let (kind, points) = if seed > 32 {
                    let count = |random: &mut Random| random.below(3) * 3 + 4 + random.below(3);
                    (
                        SurfaceKind::Bezier,
                        (count(&mut random), count(&mut random)),
                    )
                } else {
                    let count = |random: &mut Random| random.below(8) + 4;
                    let points = (count(&mut random), count(&mut random));
                    (SurfaceKind::Spline { edges }, points)
                };
                let divisions = random.below(5) << 8 | random.below(5);
                // Without the depth test, the sequence of the triangles has an effect.
                let depth_test = 0x2300_0000 | (seed / 16 % 2);
                let commands = [DIVISIONS | divisions, DEPTH_CLAMP, depth_test];
                let commands = [&identity()[..], &commands].concat();
                let net = net(&mut random, points);
                let name = format!("seed {seed}: {kind:?} {points:?}");
                compare(device, &name, &commands, Surface { kind, points }, &net);
            }
        },
    );
}

const SHAPES: u32 = 0x3700_0000;
/// The result is the new color + the old color.
const ADDITION: [u32; 4] = [0x2100_0001, 0xDF00_00AA, 0xE0FF_FFFF, 0xE1FF_FFFF];

/// The surface with the number, and its net.
fn random_surface(random: &mut Random, number: u32) -> (Surface, Vec<Vertex>) {
    let (kind, points) = match number % 3 {
        0 => (SurfaceKind::Bezier, (7, 7)),
        1 => (SurfaceKind::Spline { edges: (3, 3) }, (6, 5)),
        _ => (SurfaceKind::Spline { edges: (0, 1) }, (5, 7)),
    };
    (Surface { kind, points }, net(random, points))
}

/// The addition shows how many times the GE draws each line.
#[test]
fn the_lines_of_a_surface_have_the_pixels_of_the_reference() {
    software_gpu::run(
        "surfaces::the_lines_of_a_surface_have_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=36 {
                let mut random = Random(seed);
                let (surface, mut net) = random_surface(&mut random, seed);
                for point in &mut net {
                    point.color = point.color.map(|value| value / 16);
                }
                let changes =
                    [&[][..], &ADDITION, &[SMOOTH_LINES], &SHOW_ALPHA][seed as usize / 3 % 4];
                let divisions = random.below(4) << 8 | random.below(5);
                let settings = [SHAPES | 1, DIVISIONS | divisions, DEPTH_CLAMP];
                let commands = [&identity()[..], &settings, changes].concat();
                let mut bench = deep_bench(device);
                draw(&mut bench, &commands, &net, command(surface));
                let expected = draw_flat(device, &commands, LINES, |state| {
                    let lines = surface_lines(&surface, &net, state);
                    let ends = |ends: &[Vertex; 2]| {
                        line(&ends.map(|v| transform_after_bones(&v, state)), state)
                    };
                    lines.iter().flat_map(ends).collect()
                });
                assert_same(&format!("seed {seed}"), &bench, &expected, 0);
            }
        },
    );
}

/// The numbers 2 and 3 are points.
#[test]
fn the_points_of_a_surface_have_the_pixels_of_the_reference() {
    software_gpu::run(
        "surfaces::the_points_of_a_surface_have_the_pixels_of_the_reference",
        |device| {
            for seed in 1..=24 {
                let mut random = Random(seed);
                let (surface, net) = random_surface(&mut random, seed);
                let divisions = random.below(4) << 8 | random.below(5);
                let settings = [
                    SHAPES | (2 + seed / 3 % 2),
                    DIVISIONS | divisions,
                    DEPTH_CLAMP,
                ];
                let commands = [&identity()[..], &settings].concat();
                let mut bench = deep_bench(device);
                draw(&mut bench, &commands, &net, command(surface));
                let expected = draw_flat(device, &commands, POINTS, |state| {
                    let points = surface_points(&surface, &net, state);
                    let point = |v: &Vertex| point(&transform_after_bones(v, state), state);
                    points.iter().flat_map(point).collect()
                });
                assert_same(&format!("seed {seed}"), &bench, &expected, 0);
            }
        },
    );
}

/// The vertices of a surface have fractions. The GE keeps 1/16 pixel, and it goes toward 0.
fn on_a_step(vertex: &Vertex) -> Vertex {
    let [x, y, depth] = vertex.position;
    let step = |value: f32| (value * 16.0).trunc() / 16.0;
    Vertex {
        position: [step(x), step(y), depth.floor()],
        ..*vertex
    }
}

/// Without a transformation, the vertices of a surface are screen coordinates. The view, the light and
/// the fog have no effect.
#[test]
fn a_surface_in_through_mode_has_the_pixels_of_its_shapes() {
    software_gpu::run(
        "surfaces::a_surface_in_through_mode_has_the_pixels_of_its_shapes",
        |device| {
            for seed in 1..=48 {
                let mut random = Random(seed);
                let (surface, mut net) = random_surface(&mut random, seed);
                for point in &mut net {
                    let [x, y, depth] = point.position;
                    point.position = [(x + 1.0) * 8.0, (y + 1.0) * 8.0, depth.abs() * 40000.0];
                    point.texture = point.texture.map(|_| random.float(50.0) + 60.0);
                }
                let mut bench = deep_bench(device);
                let texture = gradient(&mut bench);
                let has_texture = [0x1E00_0000 | (seed / 16 % 2)];
                let shape = seed / 3 % 3;
                let effects = [
                    0x1700_0001, // light
                    0x1F00_0001, // fog
                    DEPTH_CLAMP & !1 | (seed / 2 % 2),
                    0x1D00_0000 | (seed / 5 % 2), // culling
                    0x9B00_0000 | (seed / 7 % 2),
                    0x5000_0000 | (seed / 4 % 2), // smooth shading
                ];
                let divisions = random.below(4) << 8 | random.below(5);
                let settings = [SHAPES | shape, DIVISIONS | divisions, THROUGH_TYPE];
                let view = random_view(&mut random);
                let commands = [&view[..], &texture, &has_texture, &effects, &settings].concat();
                draw(&mut bench, &commands, &net, command(surface));

                let mut expected = deep_bench(device);
                gradient(&mut expected);
                expected.run(&commands).unwrap();
                let state = expected.state();
                let (primitive, vertices) = match shape {
                    0 => (TRIANGLES, surface_triangles(&surface, &net, state).concat()),
                    1 => (LINES, surface_lines(&surface, &net, state).concat()),
                    _ => (POINTS, surface_points(&surface, &net, state)),
                };
                let vertices: Vec<Vertex> = vertices.iter().map(on_a_step).collect();
                let primitive = primitive | vertices.len() as u32;
                draw(&mut expected, &commands, &vertices, primitive);
                assert_same(&format!("seed {seed}"), &bench, &expected, 0);
            }
        },
    );
}

/// No source tells which coordinates the GE makes.
#[test]
fn a_surface_in_through_mode_needs_the_coordinates_of_its_texture() {
    software_gpu::run(
        "surfaces::a_surface_in_through_mode_needs_the_coordinates_of_its_texture",
        |device| {
            let mut bench = deep_bench(device);
            let texture = gradient(&mut bench);
            let draw = [THROUGH_TYPE & !3, 0x0120_0000, SPLINE | 0x0404];
            let result = bench.run(&[&texture[..], &draw].concat());
            let what = "a surface in through mode that makes its texture coordinates";
            let is_correct = matches!(
                result,
                Err(Fault::Unsupported { what: found, .. }) if found == what
            );
            assert!(is_correct, "{result:?}");
        },
    );
}

/// We do not know how many times the GE draws each point.
#[test]
fn blended_points_of_a_surface_are_a_fault() {
    software_gpu::run(
        "surfaces::blended_points_of_a_surface_are_a_fault",
        |device| {
            for factors in [0xDF00_00AA, 0xDF00_0032] {
                let mut bench = Bench::new(device);
                let blending = [ADDITION[0], factors, ADDITION[2], ADDITION[3]];
                let draw = [SHAPES | 2, 0x0120_0000, SPLINE | 0x0404];
                let result = bench.run(&[&identity()[..], &blending, &draw].concat());
                let what = "the points of a surface with the old colors";
                let is_correct = matches!(
                    result,
                    Err(Fault::Unsupported { what: found, .. }) if found == what
                );
                assert!(is_correct, "{factors:#x}: {result:?}");
            }
        },
    );
}

/// The wave of the VSH of 1.50 has these numbers. The positions are invented.
#[test]
fn a_surface_like_the_wave_has_the_pixels_of_the_reference() {
    software_gpu::run(
        "surfaces::a_surface_like_the_wave_has_the_pixels_of_the_reference",
        |device| {
            let points = (22, 11);
            let surface = Surface {
                kind: SurfaceKind::Spline { edges: (3, 3) },
                points,
            };
            let net = net(&mut Random(1), points);
            let commands = [&identity()[..], &[DIVISIONS | 0x0404]].concat();
            compare(device, "the wave", &commands, surface, &net);
        },
    );
}

#[test]
fn the_texture_coordinates_of_the_points_make_those_of_the_surface() {
    software_gpu::run(
        "surfaces::the_texture_coordinates_of_the_points_make_those_of_the_surface",
        |device| {
            for seed in 1..=12 {
                let mut random = Random(seed);
                let mut bench = deep_bench(device);
                let texture = gradient(&mut bench);
                let kind = match seed % 2 {
                    0 => SurfaceKind::Bezier,
                    _ => SurfaceKind::Spline { edges: (1, 2) },
                };
                let surface = Surface {
                    kind,
                    points: (7, 4),
                };
                let mut net = net(&mut random, surface.points);
                for vertex in &mut net {
                    vertex.texture = [(); 2].map(|()| random.float(0.4) + 0.5);
                }
                let commands = [&identity()[..], &[DIVISIONS | 0x0403], &texture].concat();
                let expected = draw_both(&mut bench, device, &commands, surface, &net);
                // The two draws round in different ways at the edge of a texel.
                assert_same(&format!("seed {seed}"), &bench, &expected, 1);
            }
        },
    );
}

/// The control points have normals, but the light uses those of the surface.
#[test]
fn the_light_uses_the_normal_of_the_surface() {
    software_gpu::run(
        "surfaces::the_light_uses_the_normal_of_the_surface",
        |device| {
            for seed in 1..=12 {
                let mut random = Random(seed);
                let settings = [DIVISIONS | 0x0304, TYPE_WITH_NORMAL];
                let commands = [&identity()[..], &settings, &lights(&mut random)].concat();
                let mut net = net(&mut random, (7, 4));
                for point in &mut net {
                    point.normal = std::array::from_fn(|_| random.float(1.0));
                }
                let surface = Surface {
                    kind: SurfaceKind::Bezier,
                    points: (7, 4),
                };
                let mut bench = deep_bench(device);
                let expected = draw_both(&mut bench, device, &commands, surface, &net);
                assert_same(&format!("seed {seed}"), &bench, &expected, 0);
            }
        },
    );
}

#[test]
fn an_environment_texture_uses_the_normal_of_the_surface() {
    software_gpu::run(
        "surfaces::an_environment_texture_uses_the_normal_of_the_surface",
        |device| {
            let kinds = [
                (SurfaceKind::Bezier, (7, 4)),
                (SurfaceKind::Spline { edges: (3, 3) }, (6, 5)),
                (SurfaceKind::Spline { edges: (0, 1) }, (5, 7)),
            ];
            for seed in 1..=24 {
                let (kind, points) = kinds[seed as usize % 3];
                let mut random = Random(seed);
                let mut bench = deep_bench(device);
                let environment = environment(&mut bench, &mut random);
                let front_face = 0x3800_0000 | (seed / 3 % 2);
                let commands = [DIVISIONS | 0x0304, front_face];
                let commands = [&identity()[..], &commands, &environment].concat();
                let net = net(&mut random, points);
                let surface = Surface { kind, points };
                let expected = draw_both(&mut bench, device, &commands, surface, &net);
                // The two draws round in different ways at the edge of a texel.
                assert_same(&format!("seed {seed}"), &bench, &expected, 1);
            }
        },
    );
}

/// The texture has one color for each patch, and the scale is 1 / patches.
#[test]
fn a_surface_makes_its_texture_coordinates_and_its_color() {
    software_gpu::run(
        "surfaces::a_surface_makes_its_texture_coordinates_and_its_color",
        |device| {
            let mut bench = Bench::new(device);
            // The surface is flat, so 4 x 4 patches with open edges cover the full buffer.
            let points = (0..49).map(|at| {
                // The averages of the knots give a linear surface.
                let part = |index: usize| [0.0, 1.0, 3.0, 6.0, 9.0, 11.0, 12.0][index] / 6.0 - 1.0;
                [part(at % 7), part(at / 7), 0.0]
            });
            let words: Vec<u32> = points.flatten().map(f32::to_bits).collect();
            bench.store(VERTICES, &words);
            bench.store(0x0803_0000, &(0..16).collect::<Vec<u32>>());
            let commands = [
                &identity()[..],
                &[
                    VERTEX_TYPE & !0x1F,
                    DIVISIONS | 0x0202,
                    float(0x48, 0.25),
                    float(0x49, 0.25),
                    0x1E00_0001,
                    0xA003_0000,
                    0xA808_0004,
                    0xB800_0202,
                    0xC300_0003,
                    0xC900_0003,
                    0x0120_0000,
                    SPLINE | 0xF << 16 | 7 << 8 | 7,
                ],
            ]
            .concat();
            bench.run(&commands).unwrap();
            bench.assert_pixels("the patches", |x, y| 0x4000_0000 | (x / 4) | (y / 4 * 4));
        },
    );
}

/// The front face of a surface has no effect on the usual culling.
#[test]
fn the_usual_culling_operates_on_a_surface() {
    software_gpu::run(
        "surfaces::the_usual_culling_operates_on_a_surface",
        |device| {
            for (order, is_mirrored, front_face) in [0, 1]
                .into_iter()
                .flat_map(|order| [(order, false, 0), (order, true, 0), (order, false, 1)])
            {
                let side = if is_mirrored { -1.0 } else { 1.0 };
                let point = |at: u16| Vertex {
                    position: [
                        side * (f32::from(at % 4) / 1.5 - 1.0),
                        f32::from(at / 4) / 1.5 - 1.0,
                        0.0,
                    ],
                    color: [0; 4],
                    ..Vertex::default()
                };
                let points: Vec<Vertex> = (0..16).map(point).collect();
                let culling = [0x1D00_0001, 0x9B00_0000 | order, 0x3800_0000 | front_face];
                let commands = [&identity()[..], &culling].concat();
                let mut bench = Bench::new(device);
                draw(&mut bench, &commands, &points, BEZIER | 0x0404);
                // The first triangle of a division goes along V first, so it is not clockwise.
                let is_drawn = (order == 1) == is_mirrored;
                let expected = if is_drawn { drawn(0) } else { OLD };
                let name =
                    format!("order {order}, mirrored {is_mirrored}, front face {front_face}");
                bench.assert_pixels(&name, |_, _| expected);
            }
        },
    );
}

#[test]
fn a_part_of_a_surface_that_we_do_not_know_is_a_fault() {
    software_gpu::run(
        "surfaces::a_part_of_a_surface_that_we_do_not_know_is_a_fault",
        |device| {
            let cases = [
                (0x2600_0001, "the culling of a surface"),
                (DIVISIONS | 0x7F7F, "a surface with too many triangles"),
            ];
            for (command, what) in cases {
                let mut bench = Bench::new(device);
                let commands = [&identity()[..], &[command, 0x0120_0000, SPLINE | 0x2020]].concat();
                let result = bench.run(&commands);
                let is_correct = matches!(
                    result,
                    Err(Fault::Unsupported { what: found, .. }) if found == what
                );
                assert!(is_correct, "{what}: {result:?}");
            }
        },
    );
}

/// Each draw has different vertices, and some of them read the old colors.
#[test]
fn one_list_gives_the_same_pixels_as_many_lists() {
    software_gpu::run(
        "surfaces::one_list_gives_the_same_pixels_as_many_lists",
        |device| {
            for seed in 1..=24 {
                let mut random = Random(seed);
                let mut together = deep_bench(device);
                let mut alone = deep_bench(device);
                let mut list = identity();
                alone.run(&list).unwrap();
                for number in 0..4 {
                    let points = (4 + random.below(4), 4 + random.below(4));
                    let address = VERTICES + number * 0x1_0000;
                    let net = words(&net(&mut random, points), 0, false);
                    together.store(address, &net);
                    alone.store(address, &net);
                    let draw = [
                        0x2100_0000 | random.below(2), // blending
                        0xDF00_0032,
                        DIVISIONS | (random.below(4) + 1) << 8 | (random.below(4) + 1),
                        0x1000_0000 | (address >> 24) << 16,
                        0x0100_0000 | address & 0xFF_FFFF,
                        [
                            SPLINE | 0xF << 16 | points.1 << 8 | points.0,
                            BEZIER | points.1 << 8 | points.0,
                            TRIANGLES | 12,
                        ][random.below(3) as usize],
                    ];
                    alone.run(&draw).unwrap();
                    list.extend(draw);
                }
                together.run(&list).unwrap();
                assert_same(&format!("seed {seed}"), &together, &alone, 0);
            }
        },
    );
}
