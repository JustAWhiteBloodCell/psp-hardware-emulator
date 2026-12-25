//! Fog, compared with the reference in `geometry`.

use crate::{
    bench::{Bench, FORMAT_8888, OLD, SMOOTH, TRIANGLES},
    geometry::Vertex,
    model::{DEPTH_CLAMP, PROJECTION, Random, draw, float, identity, matrix},
    software_gpu,
    transformation::{compare, large_triangle, random_view},
};
use sdl3::gpu::Device;

const FOG: u32 = 0x1F00_0001;
const FOG_COLOR: u32 = 0xCF00_0000;

/// The end and the slope.
fn range(end: f32, slope: f32) -> [u32; 2] {
    [float(0xCD, end), float(0xCE, slope)]
}

pub fn random_fog(random: &mut Random) -> Vec<u32> {
    let slopes = [0.25, 0.5, -0.75, 4.0, -8.0, 0.0];
    let slope = slopes[random.below(6) as usize];
    let range = range(random.float(1.5), slope);
    vec![FOG, range[0], range[1], FOG_COLOR | random.next() >> 8]
}

fn compare_scenes(device: &Device, clamp: u32, tolerance: u8) {
    for seed in 1..=30 {
        let mut random = Random(seed);
        let mut commands = random_view(&mut random);
        commands.extend(random_fog(&mut random));
        commands.extend([FORMAT_8888, clamp, SMOOTH & !1 | (seed % 2)]);
        let vertices: Vec<Vertex> = (0..30).map(|_| random.vertex(1.5)).collect();
        let name = format!("seed {seed}");
        compare(device, &name, &commands, &vertices, tolerance);
    }
}

/// Without the clamp of the depth, the GE does not cut a triangle.
#[test]
fn fog_has_the_colors_of_the_reference() {
    software_gpu::run("fog::fog_has_the_colors_of_the_reference", |device| {
        compare_scenes(device, DEPTH_CLAMP & !1, 0);
    });
}

/// Z of a vertex is less than 256, so its last bit is smaller than that of the end of the fog. The
/// projection moves the triangles back.
#[test]
fn far_fog_has_the_precision_of_the_reference() {
    software_gpu::run(
        "fog::far_fog_has_the_precision_of_the_reference",
        |device| {
            let mut back = [0.0; 16];
            for at in [0, 5, 10, 15] {
                back[at] = 1.0;
            }
            back[14] = -256.0;
            for seed in 1..=10 {
                let mut random = Random(seed);
                let commands = [
                    identity(),
                    matrix(PROJECTION, &back),
                    range(-256.0, random.float(1.0) - 3.0).to_vec(),
                    vec![FOG, FOG_COLOR | 0xFF_FFFF, FORMAT_8888, SMOOTH & !1],
                ]
                .concat();
                let vertices: Vec<Vertex> = (0..60)
                    .map(|_| Vertex {
                        color: [0; 4],
                        position: [
                            random.float(1.0),
                            random.float(1.0),
                            255.75 + random.float(0.25),
                        ],
                        ..Vertex::default()
                    })
                    .collect();
                compare(device, &format!("seed {seed}"), &commands, &vertices, 0);
            }
        },
    );
}

/// The fog of a new corner has a fraction, and the picture of the reference has only whole levels.
#[test]
fn fog_changes_in_a_cut_triangle() {
    software_gpu::run("fog::fog_changes_in_a_cut_triangle", |device| {
        compare_scenes(device, DEPTH_CLAMP, 1);
    });
}

/// The level is 0, so a pixel has the color of the fog.
#[test]
fn the_color_test_sees_the_fog() {
    software_gpu::run("fog::the_color_test_sees_the_fog", |device| {
        let fog_color = 0x12_3456;
        for (reference, clear, expected) in [
            (fog_color, 0, fog_color),
            (0xFF_FFFF, 0, OLD & 0xFF_FFFF),
            (fog_color, 0x101, 0xFF_FFFF),
        ] {
            let mut bench = Bench::new(device);
            let [end, slope] = range(0.0, 0.0);
            let test = [
                0x2700_0001,
                0xD800_0002,
                0xD900_0000 | reference,
                0xDAFF_FFFF,
            ];
            let fog = [FOG, end, slope, FOG_COLOR | fog_color, 0xD300_0000 | clear];
            let commands = [&identity()[..], &test, &fog].concat();
            draw(&mut bench, &commands, &large_triangle(0.0), TRIANGLES | 3);
            assert_eq!(
                bench.pixel(3, 3) & 0xFF_FFFF,
                expected,
                "{reference:#x}, {clear:#x}"
            );
        }
    });
}

#[test]
fn through_mode_has_no_fog() {
    software_gpu::run("fog::through_mode_has_no_fog", |device| {
        let mut bench = Bench::new(device);
        let corners = [(0, 0, 0x11_2233), (16, 0, 0x11_2233), (0, 16, 0x11_2233)];
        let commands = [FOG, FOG_COLOR | 0xFF_FFFF];
        bench.draw(&commands, TRIANGLES, &corners).unwrap();
        assert_eq!(bench.pixel(1, 1) & 0xFF_FFFF, 0x11_2233);
    });
}
