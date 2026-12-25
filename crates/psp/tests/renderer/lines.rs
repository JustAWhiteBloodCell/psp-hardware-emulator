//! The rules are in docs/hardware/graphics-engine.md#lines and #points.

use crate::{
    bench::{
        Bench, Corner, LINE_STRIP, LINES, OLD, POINTS, SIDE, SMOOTH, TARGET, drawn, scissor_end,
    },
    diamond::{Point, has_pixel},
    geometry::Vertex,
    model::{DEPTHS, Random, THROUGH_TYPE, deep_bench, draw},
    software_gpu,
};
use psp_core::address::PhysAddr;
use std::collections::HashSet;

const COLOR: u32 = 0xFF66_5544;
const COUNT_IN_STENCIL: [u32; 3] = [0x2400_0001, 0xDCFF_0001, 0xDD04_0000];

/// The pixels of a line between the corners of pixels.
fn line(start: (i16, i16), end: (i16, i16)) -> HashSet<(i32, i32)> {
    let ends = [start, end].map(|(x, y)| [x, y].map(|at| i64::from(at) * 16));
    let pixels = (0..SIDE * SIDE).map(|at| (at % SIDE, at / SIDE));
    pixels
        .filter(|&(x, y)| has_pixel(ends, x, y))
        .map(|(x, y)| (x as i32, y as i32))
        .collect()
}

fn assert_line(bench: &Bench, name: &str, pixels: &HashSet<(i32, i32)>) {
    bench.assert_pixels(name, |x, y| {
        let is_drawn = pixels.contains(&(x as i32, y as i32));
        if is_drawn { drawn(COLOR) } else { OLD }
    });
}

#[test]
fn a_line_has_the_pixels_of_its_diamonds() {
    software_gpu::run("lines::a_line_has_the_pixels_of_its_diamonds", |device| {
        let ends = (0..=14).flat_map(|at| [(at, 0), (at, 14), (0, at), (14, at)]);
        for end in ends.chain([(40, 9), (-30, 5), (7, -12)]) {
            let mut bench = Bench::new(device);
            let corners = [(7, 7, 0), (end.0, end.1, COLOR)];
            bench.draw(&[], LINES, &corners).unwrap();
            assert_line(&bench, &format!("to {end:?}"), &line((7, 7), end));
        }
    });
}

pub fn vertex(point: Point, depth: f32, red: u8) -> Vertex {
    let [x, y] = point.map(|at| f32::from(i16::try_from(at).unwrap()) / 16.0);
    Vertex {
        position: [x, y, depth],
        color: [red, 0, 0, 0],
        ..Vertex::default()
    }
}

/// Each line has a different buffer. Most lines start or end in a diamond, on its side or on its
/// corner.
#[test]
fn a_line_between_two_steps_has_the_pixels_of_its_diamonds() {
    software_gpu::run(
        "lines::a_line_between_two_steps_has_the_pixels_of_its_diamonds",
        |device| {
            let mut bench = Bench::new(device);
            let mut random = Random(1);
            for seed in 0..3000 {
                let size = [48, 256, 6000][seed % 3];
                let mut point =
                    |first: i64| [(); 2].map(|()| i64::from(random.below(size)) + first);
                let middle = 128 - i64::from(size) / 2;
                let start = if seed % 2 == 0 {
                    point(middle)
                } else {
                    point(middle).map(|at| at / 8 * 8)
                };
                let mut end = point(middle);
                if seed % 5 == 0 {
                    // A diagonal line.
                    let step = end[0] - start[0];
                    end[1] = start[1] + if seed % 10 == 0 { step } else { -step };
                }
                bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                let corners = [vertex(start, 0.0, 0), vertex(end, 0.0, 0x77)];
                draw(&mut bench, &[THROUGH_TYPE], &corners, LINES | 2);
                bench.assert_pixels(&format!("{start:?} to {end:?}"), |x, y| {
                    if has_pixel([start, end], x, y) {
                        drawn(0x77)
                    } else {
                        OLD
                    }
                });
            }
        },
    );
}

/// A pixel has the values of its center, also if the center is before the start of the line. The
/// tolerance is 1, because the host rounds in a different way.
#[test]
fn the_values_of_a_line_continue_outside_its_ends() {
    software_gpu::run(
        "lines::the_values_of_a_line_continue_outside_its_ends",
        |device| {
            let mut random = Random(1);
            for seed in 0..200 {
                let start = [(); 2].map(|()| i64::from(random.below(256)));
                let end = start.map(|at| at + i64::from(random.below(64)) - 32);
                let [red, last_red] = [(); 2].map(|()| random.below(256) as u8);
                let [depth, last_depth] = [(); 2].map(|()| random.below(65536) as u16);
                let mut bench = deep_bench(device);
                let corners = [
                    vertex(start, depth.into(), red),
                    vertex(end, last_depth.into(), last_red),
                ];
                draw(&mut bench, &[THROUGH_TYPE, SMOOTH], &corners, LINES | 2);
                let axis = usize::from((end[0] - start[0]).abs() <= (end[1] - start[1]).abs());
                let length = end[axis] - start[axis];
                for (x, y) in (0..SIDE * SIDE).map(|at| (at % SIDE, at / SIDE)) {
                    if !has_pixel([start, end], x, y) {
                        assert_eq!(bench.pixel(x, y), OLD);
                        continue;
                    }
                    let steps = i64::from([x, y][axis]) * 16 + 8 - start[axis];
                    let value = |first: i64, last: i64, limit: i64| {
                        let change = (last - first) * steps * length.signum();
                        (first + change.div_euclid(length.abs())).clamp(0, limit)
                    };
                    let name = format!("{seed}: {start:?} to {end:?}, ({x}, {y})");
                    let found = bench.pixel(x, y) as u8;
                    let expected = value(red.into(), last_red.into(), 255);
                    assert!(
                        (i64::from(found) - expected).abs() <= 1,
                        "{name}: {found}, {expected}"
                    );
                    let at = DEPTHS + (y * SIDE + x) * 2;
                    let found = u16::from_le_bytes(bench.memory.read(PhysAddr(at)).unwrap());
                    let expected = value(depth.into(), last_depth.into(), 65535);
                    assert!(
                        (i64::from(found) - expected).abs() <= 1,
                        "{name}: {found}, {expected}"
                    );
                }
            }
        },
    );
}

#[test]
fn a_line_without_a_length_has_no_pixels() {
    software_gpu::run("lines::a_line_without_a_length_has_no_pixels", |device| {
        let mut bench = Bench::new(device);
        bench
            .draw(&[], LINES, &[(5, 5, COLOR), (5, 5, COLOR)])
            .unwrap();
        bench.assert_pixels("no length", |_, _| OLD);
    });
}

/// A line has no pixel at its end. Thus no pixel gets two lines.
#[test]
fn a_strip_draws_each_pixel_one_time() {
    software_gpu::run("lines::a_strip_draws_each_pixel_one_time", |device| {
        let corners = [(1, 1, 0), (9, 1, 0), (9, 8, 0), (15, 14, 0)];
        let pixels: Vec<(i32, i32)> = corners
            .array_windows()
            .flat_map(|&[(x0, y0, _), (x1, y1, _)]| line((x0, y0), (x1, y1)))
            .collect();
        let mut bench = Bench::new(device);
        bench.draw(&COUNT_IN_STENCIL, LINE_STRIP, &corners).unwrap();
        for (x, y) in (0..SIDE * SIDE).map(|at| (at % SIDE, at / SIDE)) {
            let found = bench.pixel(x, y) >> 24;
            let count = pixels.iter().filter(|&&at| at == (x as i32, y as i32));
            assert_eq!(found, (OLD >> 24) + count.count() as u32, "({x}, {y})");
        }
    });
}

#[test]
fn separate_lines_use_two_vertices() {
    software_gpu::run("lines::separate_lines_use_two_vertices", |device| {
        let mut bench = Bench::new(device);
        let corners = [
            (1, 1, 0),
            (5, 1, COLOR),
            (1, 4, 0),
            (5, 4, COLOR),
            (9, 9, 0),
        ];
        bench.draw(&[], LINES, &corners).unwrap();
        let mut pixels = line((1, 1), (5, 1));
        pixels.extend(line((1, 4), (5, 4)));
        assert_line(&bench, "two lines", &pixels);
    });
}

/// The tolerance is 1, because the host can round a color between two vertices up or down.
#[test]
fn a_line_has_the_colors_between_its_vertices() {
    software_gpu::run(
        "lines::a_line_has_the_colors_between_its_vertices",
        |device| {
            for (start, end) in [((0, 3), (16, 3)), ((3, 0), (3, 16)), ((0, 0), (16, 16))] {
                let mut bench = Bench::new(device);
                let corners = [(start.0, start.1, 0x0000_FF00), (end.0, end.1, 0x0000_00FF)];
                bench.draw(&[SMOOTH], LINES, &corners).unwrap();
                for step in 0..16_u32 {
                    let x = if start.0 == end.0 { 3 } else { step };
                    let y = if start.1 == end.1 { 3 } else { step };
                    let [red, green, ..] = bench.pixel(x, y).to_le_bytes();
                    let expected = (2 * step + 1) * 255 / 32;
                    assert!(
                        u32::from(red).abs_diff(expected) <= 1,
                        "{end:?}, {step}: {red}"
                    );
                    let expected = 255 - expected;
                    assert!(
                        u32::from(green).abs_diff(expected) <= 1,
                        "{end:?}, {step}: {green}"
                    );
                }
            }
        },
    );
}

#[test]
fn culling_has_no_effect_on_lines_and_points() {
    software_gpu::run(
        "lines::culling_has_no_effect_on_lines_and_points",
        |device| {
            for order in [0, 1] {
                for (primitive, end) in [(LINES, (5, 1, COLOR)), (POINTS, (1, 1, COLOR))] {
                    for (first, second) in [((1, 1, COLOR), end), (end, (1, 1, COLOR))] {
                        let mut bench = Bench::new(device);
                        let culling = [0x1D00_0001, 0x9B00_0000 | order];
                        bench.draw(&culling, primitive, &[first, second]).unwrap();
                        assert_eq!(bench.pixel(1, 1), drawn(COLOR), "{primitive:#x}, {order}");
                    }
                }
            }
        },
    );
}

/// Each point has its own color, also without smooth shading.
#[test]
fn a_point_is_one_pixel() {
    software_gpu::run("lines::a_point_is_one_pixel", |device| {
        let mut bench = Bench::new(device);
        let points: [Corner; 6] = [
            (0, 0, 1),
            (15, 15, 2),
            (3, 7, 3),
            (4, 7, 4),
            (-1, 5, 5),
            (12, 13, 6),
        ];
        bench.draw(&[scissor_end(15, 15)], POINTS, &points).unwrap();
        bench.assert_pixels("points", |x, y| {
            let point = points
                .iter()
                .find(|point| (point.0, point.1) == (x as i16, y as i16));
            point.map_or(OLD, |point| drawn(point.2))
        });
    });
}

#[test]
fn lines_and_points_have_a_depth() {
    software_gpu::run("lines::lines_and_points_have_a_depth", |device| {
        const DEPTH_BUFFER: u32 = 0x0400_8000;
        let buffer = [0x9E00_8000, 0x9F00_0000 | SIDE, 0x2300_0001, 0xDE00_0001];
        for primitive in [LINES, POINTS] {
            let mut bench = Bench::new(device);
            let corners = [((0, 0, 0), 5000), ((8, 0, 0), 5000)];
            bench.draw_deep(&buffer, primitive, &corners).unwrap();
            assert_eq!(
                bench.memory.read(PhysAddr(DEPTH_BUFFER)),
                Ok(5000_u16.to_le_bytes())
            );
        }
    });
}

#[test]
fn lines_and_points_have_a_texture() {
    software_gpu::run("lines::lines_and_points_have_a_texture", |device| {
        const TEXTURE: u32 = 0x0800_8000;
        // 16 x 1 texels, without a filter, and the effect replace.
        let texture = [
            0x1E00_0001,
            0xA000_8000,
            0xA808_0010,
            0xB800_0004,
            0xC300_0003,
            0xC900_0003,
        ];
        let texels: Vec<u32> = (1..=16).collect();
        let mut bench = Bench::new(device);
        bench.store(TEXTURE, &texels);
        let line = [(0, 0, (0, 2, 0)), (16, 0, (16, 2, 0))];
        bench.draw_textured(&texture, LINES, &line).unwrap();
        let points = [(9, 0, (0, 5, 0)), (15, 0, (1, 5, 0))];
        bench.draw_textured(&[], POINTS, &points).unwrap();
        for x in 0..SIDE {
            assert_eq!(bench.pixel(x, 2), drawn(x + 1), "{x}");
        }
        assert_eq!(bench.pixel(0, 5), drawn(10));
        assert_eq!(bench.pixel(1, 5), drawn(16));
    });
}
