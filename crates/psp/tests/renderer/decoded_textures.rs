//! The renderer keeps decoded textures. See docs/design.md#decoded-textures

use crate::{
    bench::{Bench, FORMAT_8888, OLD, RECTANGLES, SIDE, TARGET, TexturedCorner},
    software_gpu,
};
use psp::renderer::{
    decoded_textures::DecodedTextures,
    texture::{Contents, Source, Texels},
};
use psp_core::{
    address::PhysAddr,
    graphics_engine::state::{Palette, TextureLevel},
    memory::Memory,
    screen::PixelFormat,
};
use sdl3::gpu::Device;

const TEXTURE: u32 = 0x0800_8000;
const SECOND_LEVEL: u32 = 0x0800_8800;
const SECOND_TEXTURE: u32 = 0x0800_9000;
const PALETTE: u32 = 0x0800_A000;
const LOAD_PALETTE: u32 = 0xC400_0020;
const REPLACE: u32 = 0xC900_0003;
const CORNERS: [TexturedCorner; 2] = [(0, 0, (0, 0, 0)), (16, 16, (16, 16, 0))];

/// A texture with 16 x 16 texels, and a second level with 8 x 8. All commands and bytes are
/// invented.
fn commands(format: u32) -> [u32; 14] {
    [
        0x1E00_0001,
        0xA000_8000, // the address of the first level
        0xA808_0010, // its stride
        0xB800_0404, // its size
        0xA100_8800,
        0xA908_0010,
        0xB900_0303,
        0xC201_0000, // two levels
        0xC300_0000 | format,
        0xB000_A000, // the palette
        0xB108_0000,
        0xC500_FF03, // 8 bits of the index, and colors of 32 bits
        LOAD_PALETTE,
        REPLACE,
    ]
}

fn bench(device: &Device, format: u32) -> Bench {
    let mut bench = Bench::new(device);
    bench.store(TEXTURE, &bytes(1));
    bench.store(SECOND_LEVEL, &bytes(2));
    bench.store(SECOND_TEXTURE, &bytes(3));
    let colors: Vec<u32> = (0..256)
        .map(|at| 0xFF00_0000 | (at * 0x0001_0305))
        .collect();
    bench.store(PALETTE, &colors);
    bench.run(&commands(format)).unwrap();
    bench
}

fn bytes(seed: u32) -> Vec<u32> {
    let word = |at: u32| (at + seed).wrapping_mul(0x9E37_79B1);
    (0..256).map(word).collect()
}

fn draw(bench: &mut Bench, commands: &[u32]) {
    bench.draw_textured(commands, RECTANGLES, &CORNERS).unwrap();
}

fn pixels(bench: &Bench) -> Vec<u8> {
    let size = (SIDE * SIDE * 4) as usize;
    bench.memory.slice(PhysAddr(TARGET), size).unwrap().to_vec()
}

fn decoded(bench: &Bench) -> u64 {
    bench.renderer.borrow().decoded_textures()
}

/// See docs/design.md#kept-buffers
#[test]
fn all_textures_share_one_upload_buffer() {
    software_gpu::run(
        "decoded_textures::all_textures_share_one_upload_buffer",
        |device| {
            let new_buffers = |bench: &Bench| bench.renderer.borrow().new_buffers();
            let mut bench = bench(device, 3);
            draw(&mut bench, &[0x1E00_0000]);
            let before = new_buffers(&bench);
            draw(&mut bench, &[0x1E00_0001]);
            assert_eq!(new_buffers(&bench), before + 1);
            draw(&mut bench, &[0xA000_9000]);
            assert_eq!(decoded(&bench), 2);
            assert_eq!(new_buffers(&bench), before + 1);
        },
    );
}

#[test]
fn a_second_draw_does_not_decode_the_texture_again() {
    software_gpu::run(
        "decoded_textures::a_second_draw_does_not_decode_the_texture_again",
        |device| {
            for format in 0..=10 {
                let mut bench = bench(device, format);
                draw(&mut bench, &[]);
                let first = pixels(&bench);
                bench.store(TARGET, &[OLD; (SIDE * SIDE) as usize]);
                draw(&mut bench, &[]);
                assert!(pixels(&bench) == first, "format {format}");
                assert_eq!(decoded(&bench), 1, "format {format}");
            }
        },
    );
}

/// After each change, the picture is the same as from a new renderer.
#[test]
fn a_change_of_the_texture_is_visible() {
    software_gpu::run(
        "decoded_textures::a_change_of_the_texture_is_visible",
        |device| {
            // The name, the format, a changed word and the changed commands.
            type Case = (&'static str, u32, Option<u32>, &'static [u32]);
            /// The nearest level, which is the second one.
            const LEVELS: [u32; 2] = [0xC600_0004, 0xC810_0001];
            let cases: [Case; 13] = [
                ("the first texel", 5, Some(TEXTURE), &[]),
                ("the last texel", 5, Some(TEXTURE + 252), &[]),
                ("a block", 9, Some(TEXTURE), &[]),
                ("the second level", 5, Some(SECOND_LEVEL), &LEVELS),
                ("a color", 5, Some(PALETTE + 0xB1 * 4), &[LOAD_PALETTE]),
                ("the format", 5, None, &[0xC300_0004]),
                ("a format with the same size", 0, None, &[0xC300_0001]),
                (
                    "the format of the palette",
                    5,
                    None,
                    &[0xC500_FF00, LOAD_PALETTE],
                ),
                ("the shift of the index", 5, None, &[0xC500_FF07]),
                ("the mask of the index", 5, None, &[0xC500_0F03]),
                ("the start of the palette", 5, None, &[0xC501_FF03]),
                ("the stride", 5, None, &[0xA808_0020]),
                ("the sequence of the bytes", 3, None, &[0xC201_0001]),
            ];
            for (name, format, word, changes) in cases {
                let mut bench = bench(device, format);
                let is_second_level = changes == LEVELS;
                draw(&mut bench, if is_second_level { &LEVELS } else { &[] });
                let first = pixels(&bench);
                if let Some(at) = word {
                    bench.store(at, &[0x1234_5678]);
                }
                draw(&mut bench, changes);

                let mut new = self::bench(device, format);
                if let Some(at) = word {
                    new.store(at, &[0x1234_5678]);
                }
                draw(&mut new, changes);
                assert!(pixels(&bench) == pixels(&new), "{name}");
                assert!(pixels(&bench) != first, "{name}");
                assert_eq!(decoded(&bench), 2, "{name}");
            }
        },
    );
}

#[test]
fn two_textures_can_use_one_address_in_turn() {
    software_gpu::run(
        "decoded_textures::two_textures_can_use_one_address_in_turn",
        |device| {
            let mut bench = bench(device, 5);
            let pictures = [1, 7, 1, 7].map(|seed| {
                bench.store(TEXTURE, &bytes(seed));
                draw(&mut bench, &[]);
                pixels(&bench)
            });
            assert!(pictures[0] != pictures[1]);
            assert_eq!(pictures[..2], pictures[2..]);
            assert_eq!(decoded(&bench), 2);
        },
    );
}

#[test]
fn a_different_address_can_have_the_same_texture() {
    software_gpu::run(
        "decoded_textures::a_different_address_can_have_the_same_texture",
        |device| {
            let mut bench = bench(device, 5);
            draw(&mut bench, &[]);
            let first = pixels(&bench);
            draw(&mut bench, &[0xA000_9000]);
            assert!(pixels(&bench) != first);
            bench.store(SECOND_TEXTURE, &bytes(1));
            draw(&mut bench, &[]);
            assert!(pixels(&bench) == first);
            assert_eq!(decoded(&bench), 2);
        },
    );
}

/// The three draws are in one list, so no other part writes the pixels to the memory.
#[test]
fn a_draw_can_change_the_texture_of_the_next_draw() {
    software_gpu::run(
        "decoded_textures::a_draw_can_change_the_texture_of_the_next_draw",
        |device| {
            const TEXTURE_TARGET: u32 = 0x0402_0000;
            const BLUE: u32 = 0x00FF_0000;
            let mut bench = bench(device, 3);
            bench.store(TEXTURE_TARGET, &[0x00_00FF; 256]);
            let read = [0xA002_0000, 0xA804_0010, 0x9C00_1000, 0x9D00_0010];
            draw(&mut bench, &read);
            assert_eq!(bench.pixel(3, 3) & 0xFF_FFFF, 0x00_00FF);

            // The rectangle without a texture has the color of its second corner.
            let corners = [(0, 0, (0, 0, BLUE)), (16, 16, (16, 16, BLUE))];
            bench.store_textured(&corners);
            let rectangle = [0x0100_2000, RECTANGLES | 2];
            let change = [0x1E00_0000, 0x9C02_0000, FORMAT_8888];
            let show = [0x1E00_0001, 0x9C00_1000];
            let list = [&[0x1280_011E][..], &change, &rectangle, &show, &rectangle].concat();
            bench.run(&list).unwrap();
            assert_eq!(bench.pixel(3, 3) & 0xFF_FFFF, BLUE);
            assert_eq!(decoded(&bench), 2);
        },
    );
}

/// 4 x 4 texels of 32 bits. The bytes and the decoded texels need 128 bytes.
fn small(address: u32) -> Source<'static> {
    Source {
        format: 3,
        is_swizzled: false,
        level: TextureLevel {
            address: PhysAddr(address),
            stride: 4,
            width: 4,
            height: 4,
        },
        palette: Palette {
            address: PhysAddr(0),
            format: PixelFormat::Rgba8888,
            shift: 0,
            mask: 0xFF,
            start: 0,
        },
        palette_level: 0,
        colors: &[0; 1024],
    }
}

fn decode(contents: &[Contents<'_>]) -> (Texels, usize) {
    let texels = contents[0].decode();
    let size = texels.rgba.len();
    (texels, size)
}

/// Uses these textures, and gives the number of decoded ones.
fn count(limit: usize, uses: &[u8]) -> u64 {
    let mut memory = Memory::new([0; 0x1000]);
    let address = |texture: u8| TEXTURE + u32::from(texture) * 0x100;
    for &texture in uses {
        let at = PhysAddr(address(texture));
        memory.slice_mut(at, 64).unwrap().fill(texture);
    }
    let mut textures = DecodedTextures::new(limit);
    for &texture in uses {
        let contents = small(address(texture)).read(&memory).unwrap();
        let result = textures.get(vec![contents], |contents| Ok::<_, ()>(decode(contents)));
        let texels = result.unwrap();
        assert_eq!(texels.rgba, [texture; 64]);
    }
    textures.count()
}

#[test]
fn the_oldest_use_goes_away_first() {
    assert_eq!(count(256, &[1, 2, 1, 2]), 2);
    // Texture 2 goes away, because texture 1 had a later use.
    assert_eq!(count(256, &[1, 2, 1, 3, 1]), 3);
    assert_eq!(count(256, &[1, 2, 1, 3, 2]), 4);
    // The limit is the last permitted size.
    assert_eq!(count(255, &[1, 2, 1]), 3);
    // A texture that is larger than the limit is also correct.
    assert_eq!(count(0, &[1, 1]), 2);
}

#[test]
fn an_error_keeps_no_texture() {
    let memory = Memory::new([0; 0x1000]);
    let mut textures = DecodedTextures::new(1024);
    let contents = || vec![small(TEXTURE).read(&memory).unwrap()];
    assert_eq!(textures.get(contents(), |_| Err(())).err(), Some(()));
    let result = textures.get(contents(), |contents| Ok::<_, ()>(decode(contents)));
    assert!(result.is_ok());
    assert_eq!(textures.count(), 1);
}

/// A waiting draw keeps its image on the GPU. An image that many draws use counts one time.
#[test]
fn the_images_of_the_waiting_draws_have_a_limit() {
    software_gpu::run(
        "decoded_textures::the_images_of_the_waiting_draws_have_a_limit",
        |device| {
            const IMAGE: usize = 16 * 16 * 4;
            const FIRST: u32 = 0xA000_8000;
            const SECOND: u32 = 0xA000_9000;
            // The addresses of the textures, the limit and the groups of draws.
            let cases = [
                (&[FIRST, SECOND, FIRST, SECOND][..], 2 * IMAGE, 1),
                (&[FIRST, SECOND, FIRST, SECOND], 2 * IMAGE - 1, 4),
                (&[FIRST, FIRST, SECOND, SECOND], 2 * IMAGE - 1, 2),
                (&[FIRST, FIRST], 1, 1),
            ];
            for (textures, limit, groups) in cases {
                let mut bench = bench(device, 5);
                bench.renderer.borrow_mut().set_most_image_bytes(limit);
                let before = bench.renderer.borrow().render_passes();
                bench.store_textured(&CORNERS);
                let draws = textures
                    .iter()
                    .flat_map(|&texture| [texture, 0x0100_2000, RECTANGLES | 2]);
                let list: Vec<u32> = [0x1280_011E].into_iter().chain(draws).collect();
                bench.run(&list).unwrap();
                let passes = bench.renderer.borrow().render_passes() - before;
                assert_eq!(passes, groups, "{textures:x?}, {limit} bytes");
            }
        },
    );
}
