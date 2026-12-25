//! The rules are in docs/hardware/graphics-engine.md#smooth-colors.

use crate::{
    bench::{Bench, LINES, SIDE, SMOOTH, TRIANGLES},
    diamond::has_pixel,
    geometry::{Place, Vertex, line_color, triangle_color},
    model::{Random, THROUGH_TYPE, draw},
    software_gpu,
};
use sdl3::gpu::Device;

pub fn vertex((place, colors): (Place, [u8; 4])) -> Vertex {
    let number = |at: i64| f32::from(i16::try_from(at).unwrap());
    let [x, y] = place.map(|at| number(at / 16) + number(at % 16) / 16.0);
    Vertex {
        position: [x, y, 0.0],
        color: colors,
        ..Vertex::default()
    }
}

/// Large shapes have less precision, and small ones have large changes.
pub fn random_place(random: &mut Random, seed: u32) -> Place {
    let size = [32, 128, 256, 2000, 30000][seed as usize % 5];
    [(); 2].map(|()| 128 - i64::from(size) / 2 + i64::from(random.below(size)))
}

pub fn center(x: u32, y: u32) -> Place {
    [x, y].map(|at| i64::from(at) * 16 + 8)
}

/// Compares red, green and blue of the pixels in the shape.
fn assert_colors(
    bench: &Bench,
    name: &str,
    tolerance: i64,
    is_in: impl Fn(u32, u32) -> bool,
    color: impl Fn(usize, Place) -> i64,
) -> u32 {
    let pixels = (0..SIDE * SIDE).map(|at| (at % SIDE, at / SIDE));
    let pixels = pixels.filter(|&(x, y)| is_in(x, y));
    let pixels = pixels.map(|(x, y)| {
        let found = bench.pixel(x, y).to_le_bytes();
        for (part, found) in found.into_iter().take(3).enumerate() {
            let expected = color(part, center(x, y)).clamp(0, 255);
            assert!(
                (i64::from(found) - expected).abs() <= tolerance,
                "{name}: part {part} of ({x}, {y}) is {found}, not {expected}"
            );
        }
    });
    pixels.count() as u32
}

/// The pixels that a triangle with one color changes.
fn mask(device: &Device, corners: &[Vertex; 3]) -> Bench {
    let mut bench = Bench::new(device);
    let corners = corners.map(|corner| Vertex {
        color: [255, 0, 0, 0],
        ..corner
    });
    draw(&mut bench, &[THROUGH_TYPE], &corners, TRIANGLES | 3);
    bench
}

type Corner = (Place, [u8; 4]);

/// Returns the number of pixels in the triangle.
fn compare_triangle(device: &Device, corners: &[Corner; 3], tolerance: i64) -> u32 {
    let vertices = corners.map(vertex);
    let mut bench = Bench::new(device);
    draw(
        &mut bench,
        &[THROUGH_TYPE, SMOOTH],
        &vertices,
        TRIANGLES | 3,
    );
    let mask = mask(device, &vertices);
    assert_colors(
        &bench,
        &format!("{corners:?}"),
        tolerance,
        |x, y| mask.pixel(x, y) as u8 == 255,
        |part, pixel| triangle_color(&corners.map(|(place, color)| (place, color[part])), pixel),
    )
}

#[test]
fn a_smooth_triangle_has_the_steps_of_the_reference() {
    software_gpu::run(
        "smooth_colors::a_smooth_triangle_has_the_steps_of_the_reference",
        |device| {
            let colors = [[200, 72, 9, 0], [136, 200, 250, 0], [72, 8, 100, 0]];
            let right_angle = |start: i64, size: i64| {
                let places = [[start; 2], [start + size, start], [start, start + size]];
                std::array::from_fn(|at| (places[at], colors[at]))
            };
            // The area is a power of 2, and then more than 2^31.
            for corners in [right_angle(0, 1024), right_angle(-30000, 65000)] {
                assert_eq!(compare_triangle(device, &corners, 0), SIDE * SIDE);
            }
            let mut pixels = 0;
            for seed in 1..=400 {
                let mut random = Random(seed);
                let corners = [(); 3].map(|()| {
                    let place = random_place(&mut random, seed);
                    (place, random.next().to_le_bytes())
                });
                pixels += compare_triangle(device, &corners, 0);
            }
            assert!(pixels > 10_000, "{pixels}");
        },
    );
}

/// The host uses floating point for a triangle with a side of 4096 pixels or more. We do not know what
/// the GE does.
#[test]
fn a_very_large_triangle_has_almost_the_same_colors() {
    software_gpu::run(
        "smooth_colors::a_very_large_triangle_has_almost_the_same_colors",
        |device| {
            let corners = [
                ([-60000, -60000], [0, 255, 10, 0]),
                ([80000, -50000], [255, 0, 100, 0]),
                ([-50000, 90000], [90, 80, 255, 0]),
            ];
            assert_eq!(compare_triangle(device, &corners, 8), SIDE * SIDE);
        },
    );
}

#[test]
fn a_smooth_line_has_the_steps_of_the_reference() {
    software_gpu::run(
        "smooth_colors::a_smooth_line_has_the_steps_of_the_reference",
        |device| {
            let mut pixels = 0;
            for seed in 1..=400 {
                let mut random = Random(seed);
                let ends = [(); 2]
                    .map(|()| (random_place(&mut random, seed), random.next().to_le_bytes()));
                let mut bench = Bench::new(device);
                draw(
                    &mut bench,
                    &[THROUGH_TYPE, SMOOTH],
                    &ends.map(vertex),
                    LINES | 2,
                );
                pixels += assert_colors(
                    &bench,
                    &format!("{seed}: {ends:?}"),
                    0,
                    |x, y| has_pixel(ends.map(|(place, _)| place), x, y),
                    |part, pixel| {
                        line_color(ends.map(|(place, color)| (place, color[part])), pixel)
                    },
                );
            }
            assert!(pixels > 1000, "{pixels}");
        },
    );
}
