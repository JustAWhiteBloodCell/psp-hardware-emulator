use crate::{
    bench::{
        Bench, Corner, LINE_STRIP, LINES, OLD, POINTS, RECTANGLES, SMOOTH, TARGET, TRIANGLE_FAN,
        TRIANGLE_STRIP, TRIANGLES, drawn, scissor_end,
    },
    geometry::Vertex,
    model::{Random, THROUGH_TYPE, assert_same, deep_bench, draw, on_a_step},
    software_gpu,
};
use psp_core::address::PhysAddr;

const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;
const BLUE: u32 = 0xFFFF_0000;

fn inside(x: u32, y: u32, start: (u32, u32), end: (u32, u32)) -> bool {
    (start.0..end.0).contains(&x) && (start.1..end.1).contains(&y)
}

/// The end corner is not in the rectangle.
#[test]
fn a_rectangle_has_the_color_of_its_second_corner() {
    software_gpu::run(
        "shapes::a_rectangle_has_the_color_of_its_second_corner",
        |device| {
            let corners = [
                [(2, 3, RED), (10, 7, BLUE)],
                [(10, 7, RED), (2, 3, BLUE)],
                [(10, 3, RED), (2, 7, BLUE)],
            ];
            for corners in corners {
                for shading in [SMOOTH, SMOOTH & !1] {
                    let mut bench = Bench::new(device);
                    bench.draw(&[shading], RECTANGLES, &corners).unwrap();
                    bench.assert_pixels(&format!("{corners:?}"), |x, y| {
                        if inside(x, y, (2, 3), (10, 7)) {
                            drawn(BLUE)
                        } else {
                            OLD
                        }
                    });
                }
            }
        },
    );
}

#[test]
fn a_draw_can_have_more_than_one_rectangle() {
    software_gpu::run(
        "shapes::a_draw_can_have_more_than_one_rectangle",
        |device| {
            let mut bench = Bench::new(device);
            // The last corner has no partner, so it draws nothing.
            let corners = [
                (0, 0, 0),
                (4, 4, RED),
                (2, 2, 0),
                (6, 6, GREEN),
                (0, 0, BLUE),
            ];
            bench.draw(&[], RECTANGLES, &corners).unwrap();
            bench.assert_pixels("two rectangles", |x, y| {
                if inside(x, y, (2, 2), (6, 6)) {
                    drawn(GREEN)
                } else if inside(x, y, (0, 0), (4, 4)) {
                    drawn(RED)
                } else {
                    OLD
                }
            });
        },
    );
}

#[test]
fn a_triangle_draws_the_pixels_with_their_center_in_it() {
    software_gpu::run(
        "shapes::a_triangle_draws_the_pixels_with_their_center_in_it",
        |device| {
            let mut bench = Bench::new(device);
            let corners = [(0, 0, RED), (8, 0, GREEN), (0, 8, BLUE)];
            bench.draw(&[], TRIANGLES, &corners).unwrap();
            // The centers on the long side are not in the triangle.
            bench.assert_pixels(
                "a triangle",
                |x, y| if x + y < 7 { drawn(BLUE) } else { OLD },
            );
        },
    );
}

/// The square has no gap and no double pixel between its triangles.
#[test]
fn a_strip_and_a_fan_make_a_square() {
    software_gpu::run("shapes::a_strip_and_a_fan_make_a_square", |device| {
        let strip = [(1, 1, 0), (9, 1, 0), (1, 9, RED), (9, 9, GREEN)];
        let fan = [(1, 1, 0), (9, 1, 0), (9, 9, RED), (1, 9, GREEN)];
        for (primitive, corners) in [(TRIANGLE_STRIP, strip), (TRIANGLE_FAN, fan)] {
            let mut bench = Bench::new(device);
            bench.draw(&[], primitive, &corners).unwrap();
            let count = |color| {
                let pixels = (0..256).map(|index| bench.pixel(index % 16, index / 16));
                pixels.filter(|&pixel| pixel == color).count()
            };
            assert_eq!(count(drawn(RED)) + count(drawn(GREEN)), 64);
            assert_eq!(count(OLD), 256 - 64);
            assert!(count(drawn(RED)) >= 28 && count(drawn(GREEN)) >= 28);
        }
    });
}

/// The GE drops the fraction of a color.
#[test]
fn smooth_shading_mixes_the_colors_of_the_corners() {
    software_gpu::run(
        "shapes::smooth_shading_mixes_the_colors_of_the_corners",
        |device| {
            let mut bench = Bench::new(device);
            let corners = [(0, 0, 0), (16, 0, 0xFF), (0, 16, 0xFF00)];
            bench.draw(&[SMOOTH], TRIANGLES, &corners).unwrap();
            for (x, y) in [(0, 0), (3, 1), (7, 7), (14, 0), (0, 14)] {
                let expected = [x, y].map(|side| (2 * side + 1) * 255 / 32);
                let color = expected[0] | expected[1] << 8;
                assert_eq!(bench.pixel(x, y), drawn(color), "({x}, {y})");
            }
        },
    );
}

#[test]
fn the_scissor_and_the_region_limit_a_shape() {
    software_gpu::run(
        "shapes::the_scissor_and_the_region_limit_a_shape",
        |device| {
            let start = 0xD400_0000 | 2 << 10 | 3;
            let region = |x: u32, y: u32| 0x1600_0000 | y << 10 | x;
            let areas = [
                (scissor_end(8, 9), region(1023, 1023), (9, 10)),
                (scissor_end(8, 9), region(5, 6), (6, 7)),
                // The end is before the start, so there are no pixels.
                (scissor_end(1, 9), region(1023, 1023), (0, 0)),
            ];
            for (scissor, region, end) in areas {
                let mut bench = Bench::new(device);
                // The corners are far from the buffer.
                let corners = [(-3000, -3000, 0), (3000, 3000, RED)];
                bench
                    .draw(&[start, scissor, region], RECTANGLES, &corners)
                    .unwrap();
                bench.assert_pixels(&format!("the end {end:?}"), |x, y| {
                    if inside(x, y, (3, 2), end) {
                        drawn(RED)
                    } else {
                        OLD
                    }
                });
            }
        },
    );
}

/// Order 0 does not draw the clockwise triangles, and order 1 does not draw the other ones.
#[test]
fn culling_uses_the_direction_of_a_triangle() {
    software_gpu::run(
        "shapes::culling_uses_the_direction_of_a_triangle",
        |device| {
            let clockwise: [Corner; 3] = [(0, 0, RED), (8, 0, RED), (0, 8, RED)];
            let reversed = [clockwise[0], clockwise[2], clockwise[1]];
            let clear = 0xD300_0101;
            for (order, corners, commands, is_drawn) in [
                (0, clockwise, vec![], false),
                (0, reversed, vec![], true),
                (1, clockwise, vec![], true),
                (1, reversed, vec![], false),
                (0, clockwise, vec![clear], true),
            ] {
                let mut bench = Bench::new(device);
                let culling = [0x1D00_0001, 0x9B00_0000 | order];
                let commands = [&culling[..], &commands].concat();
                bench.draw(&commands, TRIANGLES, &corners).unwrap();
                let expected = if is_drawn { drawn(RED) } else { OLD };
                assert_eq!(
                    bench.pixel(1, 1),
                    expected,
                    "{order} {corners:?} {commands:x?}"
                );
            }
        },
    );
}

#[test]
fn culling_keeps_all_parts_of_a_strip_and_all_rectangles() {
    software_gpu::run(
        "shapes::culling_keeps_all_parts_of_a_strip_and_all_rectangles",
        |device| {
            let strip: &[Corner] = &[(0, 0, RED), (8, 0, RED), (0, 8, RED), (8, 8, RED)];
            let fan: &[Corner] = &[(0, 0, RED), (8, 0, RED), (8, 8, RED), (0, 8, RED)];
            let rectangle: &[Corner] = &[(0, 8, RED), (8, 0, RED)];
            let shapes = [
                (TRIANGLE_STRIP, strip),
                (TRIANGLE_FAN, fan),
                (RECTANGLES, rectangle),
            ];
            for (primitive, corners) in shapes {
                let mut bench = Bench::new(device);
                let culling = [0x1D00_0001, 0x9B00_0001];
                bench.draw(&culling, primitive, corners).unwrap();
                bench.assert_pixels(&format!("{primitive:#x}"), |x, y| {
                    if inside(x, y, (0, 0), (8, 8)) {
                        drawn(RED)
                    } else {
                        OLD
                    }
                });
            }
        },
    );
}

/// The CPU can change the buffer between two lists.
#[test]
fn each_list_reads_the_buffer_again() {
    software_gpu::run("shapes::each_list_reads_the_buffer_again", |device| {
        let mut bench = Bench::new(device);
        bench
            .draw(&[], RECTANGLES, &[(0, 0, 0), (2, 2, RED)])
            .unwrap();
        bench
            .memory
            .write(PhysAddr(TARGET), 5_u32.to_le_bytes())
            .unwrap();
        bench
            .draw(&[], RECTANGLES, &[(1, 0, 0), (2, 2, BLUE)])
            .unwrap();
        assert_eq!(bench.pixel(0, 0), 5);
        assert_eq!(bench.pixel(0, 1), drawn(RED));
        assert_eq!(bench.pixel(1, 1), drawn(BLUE));
    });
}

/// The GE keeps 1/16 pixel of a position. It drops the other bits, so a small negative number is 0.
#[test]
fn a_position_in_through_mode_goes_to_a_step() {
    software_gpu::run(
        "shapes::a_position_in_through_mode_goes_to_a_step",
        |device| {
            let primitives = [
                POINTS,
                LINES,
                LINE_STRIP,
                TRIANGLES,
                TRIANGLE_STRIP,
                TRIANGLE_FAN,
                RECTANGLES,
            ];
            for (seed, primitive) in (1..=210).zip(primitives.into_iter().cycle()) {
                let mut random = Random(seed);
                // Half of the positions are near the first pixel.
                let limit = [0.5, 16.0][seed as usize / 7 % 2];
                let vertices: Vec<Vertex> = (0..12).map(|_| random.vertex(limit)).collect();
                let vertices: Vec<Vertex> = vertices.iter().map(in_front).collect();
                let steps: Vec<Vertex> = vertices.iter().map(on_a_step).collect();
                let [exact, expected] = [vertices, steps].map(|vertices| {
                    let mut bench = deep_bench(device);
                    draw(
                        &mut bench,
                        &[THROUGH_TYPE, SMOOTH],
                        &vertices,
                        primitive | 12,
                    );
                    bench
                });
                assert_same(
                    &format!("{primitive:#x}, seed {seed}"),
                    &exact,
                    &expected,
                    0,
                );
            }
        },
    );
}

fn in_front(vertex: &Vertex) -> Vertex {
    let [x, y, _] = vertex.position;
    Vertex {
        position: [x, y, 0.0],
        ..*vertex
    }
}
