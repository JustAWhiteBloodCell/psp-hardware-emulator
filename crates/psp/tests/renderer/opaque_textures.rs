//! The renderer must know the alpha of each texel to draw a shape without the old colors.
//! See docs/design.md#old-colors
//!
//! Each test draws two times. In the second bench, a stencil test that changes nothing makes the
//! copy necessary, so the shader does the full calculation.

use crate::{
    bench::{Bench, RECTANGLES, SIDE, TARGET, TexturedCorner},
    model::Random,
    software_gpu,
};
use psp_core::address::PhysAddr;
use sdl3::gpu::Device;

const BLENDING: [u32; 2] = [0x2100_0001, 0xDF00_0032];
/// Each pixel passes, and it keeps its stencil value.
const NEEDS_COPY: [u32; 3] = [0x2400_0001, 0xDC00_0001, 0xDD00_0000];
const TEXTURE: u32 = 0x0800_8000;
const PALETTE: u32 = 0x0800_A000;
/// 8 x 8 texels with a stride of 16. The linear filter reads the texels beside each other.
const SETTINGS: [u32; 7] = [
    0x1E00_0001,
    0xA000_8000,
    0xA808_0010,
    0xB800_0303,
    0xC200_0000,
    0xC600_0101,
    0xC900_0103, // the color and the alpha of the texel
];
const LOAD_PALETTE: [u32; 4] = [0xB000_A000, 0xB108_0000, 0xC500_FF03, 0xC400_0001];
const WHITE: u32 = 0xFFFF_FFFF;
const FULL: [TexturedCorner; 2] = [(0, 0, (0, 0, WHITE)), (8, 8, (16, 16, WHITE))];

struct Pair([Bench; 2]);

impl Pair {
    fn new(device: &Device) -> Self {
        let mut benches = [(); 2].map(|()| Bench::new(device));
        for bench in &mut benches {
            bench.run(&[&SETTINGS[..], &BLENDING].concat()).unwrap();
        }
        benches[1].run(&NEEDS_COPY).unwrap();
        Self(benches)
    }

    fn store(&mut self, at: u32, words: &[u32]) {
        for bench in &mut self.0 {
            bench.store(at, words);
        }
    }

    /// Compares the bytes of the two benches. The result tells if the first one made a copy.
    fn copies(&mut self, name: &str, draw: impl Fn(&mut Bench)) -> bool {
        let copies = self.0.each_mut().map(|bench| {
            let before = bench.renderer.borrow().copied_pixels();
            draw(bench);
            bench.write_all();
            bench.renderer.borrow().copied_pixels() != before
        });
        assert!(copies[1], "{name}: the second bench needs its copy");
        let pixels = self.0.each_ref().map(pixels);
        assert!(pixels[0] == pixels[1], "{name}: different pixels");
        copies[0]
    }
}

/// The bytes of two color buffers.
fn pixels(bench: &Bench) -> Vec<u8> {
    let size = 0x1000 + (SIDE * SIDE * 4) as usize;
    bench
        .memory
        .read_range(PhysAddr(TARGET), size)
        .unwrap()
        .into_owned()
}

#[test]
fn the_present_texels_decide() {
    software_gpu::run("opaque_textures::the_present_texels_decide", |device| {
        let mut pair = Pair::new(device);
        // The words of the texels, one other last word, the format and the need of a copy.
        let cases = [
            ("32 bits", 0xFF11_2233, 0xFF11_2233, 3, false),
            (
                "a new texel at the same address",
                0xFF11_2233,
                0xFE11_2233,
                3,
                true,
            ),
            ("the first texels again", 0xFF11_2233, 0xFF11_2233, 3, false),
            ("a different format", 0xFF11_2233, 0xFF11_2233, 1, true),
            ("1 bit of alpha", 0x8123_8456, 0x8123_8456, 1, false),
            ("4 bits of alpha", 0xF123_F456, 0xF123_F456, 2, false),
            ("4 bits, one texel", 0xF123_F456, 0xE123_F456, 2, true),
            ("no alpha", 0, 0, 0, false),
        ];
        for (name, word, last, format, expected) in cases {
            pair.store(TEXTURE, &[word; 128]);
            // The last texel of the last line. The texels after it are not a part of the texture.
            let bytes = if format == 3 { 4 } else { 2 };
            pair.store(TEXTURE + (7 * 16 + 8) * bytes - 4, &[last]);
            let format = [0xC300_0000 | format];
            let copies = pair.copies(name, |bench| {
                bench.draw_textured(&format, RECTANGLES, &FULL).unwrap();
            });
            assert_eq!(copies, expected, "{name}");
        }
    });
}

#[test]
fn the_present_palette_decides() {
    software_gpu::run("opaque_textures::the_present_palette_decides", |device| {
        let mut pair = Pair::new(device);
        pair.store(TEXTURE, &[0x0101_0101; 32]);
        // No texel uses the first color.
        for (color, expected) in [
            (0xFF11_2233, false),
            (0x7F11_2233, true),
            (0xFF11_2233, false),
        ] {
            pair.store(PALETTE, &[0, color]);
            let commands = [&LOAD_PALETTE[..], &[0xC300_0005]].concat();
            let copies = pair.copies("palette", |bench| {
                bench.draw_textured(&commands, RECTANGLES, &FULL).unwrap();
            });
            assert_eq!(copies, expected, "{color:#x}");
        }
    });
}

/// The GE reads 0 there, and only a format without alpha is then opaque.
#[test]
fn a_texture_without_memory_has_its_alpha_from_the_format() {
    software_gpu::run(
        "opaque_textures::a_texture_without_memory_has_its_alpha_from_the_format",
        |device| {
            let mut pair = Pair::new(device);
            for (format, expected) in [(0, false), (1, true), (2, true), (3, true)] {
                let commands = [0xA000_0000, 0xA800_0010, 0xC300_0000 | format];
                let copies = pair.copies("no memory", |bench| {
                    bench.draw_textured(&commands, RECTANGLES, &FULL).unwrap();
                });
                assert_eq!(copies, expected, "format {format}");
            }
        },
    );
}

/// One list draws a picture and then uses it as a texture, so its texels are only on the GPU.
#[test]
fn a_picture_of_the_gpu_can_be_the_texture() {
    software_gpu::run(
        "opaque_textures::a_picture_of_the_gpu_can_be_the_texture",
        |device| {
            let mut pair = Pair::new(device);
            for (alpha, expected) in [(0xFF, false), (0x80, true), (0xFF, false)] {
                let color = alpha << 24 | 0x0044_8800 | alpha;
                let picture = [(0, 0, (0, 0, color)), (0, 0, (16, 16, color))];
                let commands = [
                    0x1280_011E,
                    0x0100_2000,
                    0x9C00_1000,
                    0xD300_0301, // clear mode writes the color and the alpha
                    RECTANGLES | 2,
                    0xD300_0000,
                    0x9C00_2000,
                    0xA000_1000,
                    0xA804_0010,
                    0xC300_0003,
                    RECTANGLES | 2,
                ];
                let copies = pair.copies("picture", |bench| {
                    bench.store_textured(&[picture, FULL].concat());
                    bench.run(&commands).unwrap();
                });
                assert_eq!(copies, expected, "{alpha:#x}");
            }
        },
    );
}

/// In the image of the host, a small level has unused texels with an alpha of 0 beside it, and it
/// is directly below a larger one. The filter must read none of them.
#[test]
fn the_filter_reads_no_texel_outside_its_level() {
    software_gpu::run(
        "opaque_textures::the_filter_reads_no_texel_outside_its_level",
        |device| {
            let mut pair = Pair::new(device);
            let mut random = Random(7);
            let mut texels =
                || -> Vec<u32> { (0..16 * 8).map(|_| random.next() | 0xFF00_0000).collect() };
            pair.store(TEXTURE, &texels());
            pair.store(TEXTURE + 0x400, &texels());
            pair.store(TEXTURE + 0x800, &texels());
            let levels = [
                0xA100_8400,
                0xA908_0010,
                0xB900_0202,
                0xA200_8800,
                0xAA08_0010,
                0xBA00_0101,
                0xC202_0000,
                0xC300_0003,
                0xC600_0107, // linear, with a mix of two levels
            ];
            for clamp in [0xC700_0000, 0xC700_0101, 0xC700_0001] {
                for (u, v) in [(3, 5), (8, 8), (13, 11), (24, 19), (40, 40), (90, 77)] {
                    let corners = [(0, 0, (0, 0, WHITE)), (u, v, (16, 16, WHITE))];
                    let commands = [&levels[..], &[clamp]].concat();
                    let name = format!("{clamp:#x}, {u}, {v}");
                    let copies = pair.copies(&name, |bench| {
                        bench
                            .draw_textured(&commands, RECTANGLES, &corners)
                            .unwrap();
                    });
                    assert!(!copies, "{name}");
                }
            }
        },
    );
}
