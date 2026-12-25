//! The drawing area can be wider than the stride of the buffer.
//! See docs/hardware/graphics-engine.md#buffers

use crate::{
    bench::{
        Bench, LINES, OLD, POINTS, RECTANGLES, SIDE, SMOOTH, TARGET, TRIANGLE_STRIP, TRIANGLES,
    },
    geometry::Vertex,
    model::{DEPTHS, Random, THROUGH_TYPE, deep_bench, draw, float, identity},
    software_gpu,
};
use psp_core::{address::PhysAddr, fault::Fault};
use sdl3::gpu::Device;

/// All lines are different.
const DITHER: [u32; 5] = [
    0x2000_0001,
    0xE200_1D0C,
    0xE300_F3E2,
    0xE400_0C1D,
    0xE500_E2F3,
];
const STRIDE: u32 = 0x9D00_0000;
const DEPTH_STRIDE: u32 = 0x9F04_0000;
const DEPTH_TEST: u32 = 0x2300_0000;
/// The new bits and the inverse of the old bits. Thus the sequence of two pixels has an effect.
const AND_WITH_INVERSE: [u32; 2] = [0x2800_0001, 0xE600_0002];
const COLOR_BITS: u32 = 0xFF_FFFF;
/// In each draw.
const VERTICES: usize = 12;

fn depth(bench: &Bench, at: usize) -> u16 {
    let at = PhysAddr(DEPTHS + at as u32 * 2);
    u16::from_le_bytes(bench.memory.read(at).unwrap())
}

fn color(bench: &Bench, at: usize) -> u32 {
    let at = PhysAddr(TARGET + at as u32 * 4);
    u32::from_le_bytes(bench.memory.read(at).unwrap())
}

#[derive(Clone, Copy, Debug)]
struct Buffer {
    stride: u32,
    has_depth: bool,
    has_logic: bool,
}

/// The number of vertices of a shape. All triangles of a strip are one shape here.
fn shape_size(primitive: u32) -> usize {
    match primitive {
        POINTS => 1,
        LINES | RECTANGLES => 2,
        TRIANGLES => 3,
        _ => VERTICES,
    }
}

/// With the depth test, all vertices of a shape have the same depth. The host calculates other depths, and they can be
/// different by 1 at a different place.
fn vertices(random: &mut Random, primitive: u32, is_through: bool, has_depth: bool) -> Vec<Vertex> {
    let mut depth = 0.0;
    let vertices = (0..VERTICES).map(|at| {
        let vertex = random.vertex(1.2);
        let ([x, y, z], [_, green, blue, alpha]) = (vertex.position, vertex.color);
        if !has_depth || at.is_multiple_of(shape_size(primitive)) {
            depth = z / 2.0;
        }
        // Without through mode, the screen is from -1 to 1.
        let position = if is_through {
            [x * 8.0 + 8.0, y * 8.0 + 8.0, (depth.abs() * 1000.0).floor()]
        } else {
            [x, y, depth]
        };
        // The red shows that a pixel is in the shape.
        Vertex {
            position,
            color: [255, green, blue, alpha],
            ..vertex
        }
    });
    vertices.collect()
}

/// Draws one shape after the other into a buffer that is as wide as the drawing area. Then it moves
/// the pixels into the narrow buffer, from top to bottom.
fn expected(
    device: &Device,
    commands: &[u32],
    shapes: &[&[Vertex]],
    primitive: u32,
    Buffer {
        stride,
        has_depth,
        has_logic,
    }: Buffer,
) -> Vec<(u32, u16)> {
    let mut buffer = vec![(OLD, 0); (SIDE * SIDE) as usize];
    for shape in shapes {
        let mut bench = deep_bench(device);
        draw(&mut bench, commands, shape, primitive | shape.len() as u32);
        for at in 0..(SIDE * SIDE) as usize {
            let new = color(&bench, at);
            if new == OLD {
                continue;
            }
            let (x, y) = (at as u32 % SIDE, at as u32 / SIDE);
            let (pixel, old_depth) = &mut buffer[(y * stride + x) as usize];
            let new_depth = depth(&bench, at);
            if !has_depth || new_depth >= *old_depth {
                let kept = if has_logic { *pixel } else { 0 };
                *pixel = new & !kept & COLOR_BITS | *pixel & !COLOR_BITS;
                *old_depth = if has_depth { new_depth } else { *old_depth };
            }
        }
    }
    buffer
}

fn compare(device: &Device, name: &str, commands: &[u32], primitive: u32, seed: u32) {
    let mut random = Random(seed);
    let buffer = Buffer {
        stride: [4, 8, 12][seed as usize % 3],
        has_depth: seed % 2 == 0,
        has_logic: seed % 4 < 2,
    };
    let is_through = commands.contains(&THROUGH_TYPE);
    let vertices = vertices(&mut random, primitive, is_through, buffer.has_depth);
    let mut bench = deep_bench(device);
    let changes = [
        &[
            STRIDE | buffer.stride,
            DEPTH_STRIDE | buffer.stride,
            DEPTH_TEST | u32::from(buffer.has_depth),
        ],
        &AND_WITH_INVERSE[usize::from(!buffer.has_logic) * 2..],
        commands,
    ];
    draw(
        &mut bench,
        &changes.concat(),
        &vertices,
        primitive | VERTICES as u32,
    );
    // Each triangle of a strip is a shape.
    let shapes: Vec<&[Vertex]> = if primitive == TRIANGLE_STRIP {
        vertices.windows(3).collect()
    } else {
        vertices.chunks(shape_size(primitive)).collect()
    };
    let expected = expected(device, commands, &shapes, primitive, buffer);
    for (at, expected) in expected.into_iter().enumerate() {
        let found = (color(&bench, at), depth(&bench, at));
        assert_eq!(found, expected, "{name}, {buffer:?}, seed {seed}: {at}");
    }
}

/// The fog keeps the red of the shapes.
fn fog() -> [u32; 4] {
    [0x1F00_0001, float(0xCD, 1.0), float(0xCE, 0.5), 0xCF20_40FF]
}

#[test]
fn a_pixel_after_the_stride_is_in_the_next_line() {
    software_gpu::run(
        "stride::a_pixel_after_the_stride_is_in_the_next_line",
        |device| {
            let primitives = [POINTS, LINES, TRIANGLES, TRIANGLE_STRIP, RECTANGLES];
            for (seed, primitive) in (1..=60).zip(primitives.into_iter().cycle()) {
                let through = [&[THROUGH_TYPE, SMOOTH], &DITHER[..]].concat();
                compare(device, "through mode", &through, primitive, seed);
                let model = [identity(), vec![SMOOTH]].concat();
                compare(device, "transformation", &model, primitive, seed);
                let fog = [&model[..], &fog()].concat();
                compare(device, "fog", &fog, primitive, seed);
            }
        },
    );
}

/// The renderer reads the positions of a model only if there are many shapes.
#[test]
fn the_wait_for_positions_has_no_effect_on_a_narrow_buffer() {
    software_gpu::run(
        "stride::the_wait_for_positions_has_no_effect_on_a_narrow_buffer",
        |device| {
            for primitive in [TRIANGLES, RECTANGLES] {
                let [first, second] = [0, usize::MAX].map(|fewest| {
                    let mut random = Random(9);
                    let vertices: Vec<Vertex> = (0..36).map(|_| random.vertex(1.2)).collect();
                    let mut bench = deep_bench(device);
                    bench.renderer.borrow_mut().set_fewest_to_read(fewest);
                    let changes = [STRIDE | 8, DEPTH_STRIDE | 8, SMOOTH];
                    let commands = [&changes[..], &AND_WITH_INVERSE, &identity()].concat();
                    draw(&mut bench, &commands, &vertices, primitive | 36);
                    (0..(SIDE * SIDE) as usize)
                        .map(|at| (color(&bench, at), depth(&bench, at)))
                        .collect::<Vec<_>>()
                });
                assert_eq!(first, second, "{primitive:#x}");
            }
        },
    );
}

/// A color and its depth have the same place in the images of the renderer.
#[test]
fn a_wide_area_with_two_different_strides_is_a_fault() {
    software_gpu::run(
        "stride::a_wide_area_with_two_different_strides_is_a_fault",
        |device| {
            let mut bench = deep_bench(device);
            let result = bench.draw(&[STRIDE | 8], RECTANGLES, &[(0, 0, 0), (4, 4, 0)]);
            let what =
                "a drawing area that is wider than the stride, with a different depth stride";
            let fault = Fault::Unsupported {
                device: "renderer",
                what,
                value: SIDE,
            };
            assert_eq!(result, Err(fault));
        },
    );
}
