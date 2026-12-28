//! The window can get a picture from the GPU without the memory. See docs/design.md#screen-image

use crate::{
    bench::{Bench, RECTANGLES, SMOOTH, TRIANGLES, scissor_end},
    software_gpu,
};
use psp_core::{
    address::PhysAddr,
    scanout::Framebuffer,
    screen::{HEIGHT, PixelFormat, WIDTH},
};
use sdl3::gpu::Device;

const STRIDE: u32 = 512;
/// Two color buffers of 32 bits, and one for depths. `Bench` reads a byte before them.
const FIRST: u32 = 0x0401_0000;
const SECOND: u32 = 0x040A_0000;
const DEPTHS: u32 = 0x0414_0000;
const DEPTH_TEST_ON: u32 = 0x2300_0001;
const BLENDING: [u32; 2] = [0x2100_0001, 0xDF00_0032];
const DITHERING: [u32; 5] = [
    0x2000_0001,
    0xE200_1D0C,
    0xE300_F3E2,
    0xE400_0C1D,
    0xE500_E2F3,
];
const FORMATS: [PixelFormat; 4] = [
    PixelFormat::Rgb565,
    PixelFormat::Rgba5551,
    PixelFormat::Rgba4444,
    PixelFormat::Rgba8888,
];

fn picture(address: u32) -> Framebuffer {
    Framebuffer {
        address: PhysAddr(address),
        stride: STRIDE as usize,
        format: PixelFormat::Rgba8888,
    }
}

/// Selects this color buffer. The depth buffer is off, but its address is correct.
fn settings(picture: &Framebuffer) -> [u32; 6] {
    let format = FORMATS.iter().position(|&format| format == picture.format);
    [
        0x9C00_0000 | picture.address.0 & 0xFF_FFFF,
        0x9D04_0000 | picture.stride as u32,
        0xD200_0000 | format.unwrap() as u32,
        0x9E00_0000 | DEPTHS & 0xFF_FFFF,
        0x9F04_0000 | STRIDE,
        scissor_end(WIDTH as u32 - 1, HEIGHT as u32 - 1),
    ]
}

/// Draws a rectangle, and nobody reads the buffer.
fn draw(bench: &mut Bench, address: u32, more: &[u32], left: i16, color: u32) {
    let commands = [&settings(&picture(address))[..], more].concat();
    let corners = [(left, 3, color), (left + 90, 250, color)];
    bench.draw(&commands, RECTANGLES, &corners).unwrap();
}

/// The colors of the screen image, without alpha.
fn screen(bench: &Bench) -> Vec<u8> {
    let image = bench.screen.look(|image| image.download().unwrap());
    let rgba = image.expect("a picture");
    let (pixels, _) = rgba.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|pixel| &pixel[..3])
        .copied()
        .collect()
}

/// Uploads, write-backs, render passes and openings.
fn counts(bench: &Bench) -> [u64; 4] {
    let renderer = bench.renderer.borrow();
    [
        renderer.target_uploads(),
        renderer.target_write_backs(),
        renderer.render_passes(),
        bench.memory.openings(),
    ]
}

fn assert_shows(bench: &Bench, name: &str, picture: &Framebuffer) {
    assert_eq!(bench.memory.show(picture), Ok(true), "{name}");
    let screen = screen(bench);
    let memory = picture.rgb(&bench.memory).unwrap();
    let different = screen.iter().zip(&memory).filter(|(a, b)| a != b).count();
    assert_eq!((screen.len(), different), (memory.len(), 0), "{name}");
}

/// Each possible pixel of 16 bits. With 32 bits, each channel has all its values.
fn store_all_values(bench: &mut Bench, format: PixelFormat) {
    let pixels = (0..STRIDE * HEIGHT as u32).map(|at| {
        let number = at / STRIDE * WIDTH as u32 + at % STRIDE;
        match format {
            PixelFormat::Rgba8888 => number.wrapping_mul(0x0305_0701).to_le_bytes().to_vec(),
            PixelFormat::Rgb565 | PixelFormat::Rgba5551 | PixelFormat::Rgba4444 => {
                (number as u16).to_le_bytes().to_vec()
            }
        }
    });
    let bytes: Vec<u8> = pixels.flatten().collect();
    let words: Vec<u32> = bytes
        .as_chunks()
        .0
        .iter()
        .map(|&word| u32::from_le_bytes(word))
        .collect();
    bench.store(FIRST, &words);
}

/// The draws stay in the right part, so the left part has the pixels from the memory.
#[test]
fn the_screen_image_has_the_pixels_of_the_memory() {
    software_gpu::run(
        "screen_image::the_screen_image_has_the_pixels_of_the_memory",
        |device| {
            for format in FORMATS {
                let picture = Framebuffer {
                    format,
                    ..picture(FIRST)
                };
                let mut bench = Bench::new(device);
                store_all_values(&mut bench, format);
                let old = picture.rgb(&bench.memory).unwrap();
                assert_eq!(bench.memory.show(&picture), Ok(false), "no draw");
                let commands = [&settings(&picture)[..], &BLENDING, &DITHERING, &[SMOOTH]].concat();
                let corners = [
                    (200, 0, 0xFF00_00FF),
                    (479, 10, 0x80FF_FF00),
                    (300, 271, 0x40FF_00FF),
                ];
                bench.draw(&commands, TRIANGLES, &corners).unwrap();
                assert_shows(&bench, &format!("{format:?}"), &picture);
                let new = picture.rgb(&bench.memory).unwrap();
                assert_ne!(new, old, "{format:?}: the draw has no effect");
                assert_eq!(new[..200 * 3], old[..200 * 3], "{format:?}");
            }
        },
    );
}

/// The waiting draws use the last targets, so `show` must not change the sequence.
#[test]
fn a_different_buffer_does_not_disturb_the_waiting_draws() {
    software_gpu::run(
        "screen_image::a_different_buffer_does_not_disturb_the_waiting_draws",
        |device| {
            let [shown, reference] = [true, false].map(|shows| {
                let mut bench = Bench::new(device);
                draw(&mut bench, FIRST, &[], 10, 0xFF00_00FF);
                draw(&mut bench, SECOND, &[], 50, 0xFF00_FF00);
                if shows {
                    let before = counts(&bench);
                    assert_eq!(bench.memory.show(&picture(FIRST)), Ok(true));
                    assert_eq!(counts(&bench), before, "the draws still wait");
                }
                draw(&mut bench, SECOND, &BLENDING, 100, 0x80FF_0000);
                if shows {
                    let [uploads, write_backs, passes, openings] = counts(&bench);
                    assert_shows_without_a_read(&bench, SECOND);
                    let [_, _, new_passes, _] = counts(&bench);
                    assert!(new_passes > passes, "the GPU gets the waiting draws");
                    let expected = [uploads, write_backs, new_passes, openings];
                    assert_eq!(counts(&bench), expected);
                }
                draw(&mut bench, SECOND, &[], 300, 0xFFFF_FFFF);
                draw(&mut bench, FIRST, &[], 200, 0xFF12_3456);
                bench.save()
            });
            assert!(shown == reference);
        },
    );
}

fn assert_shows_without_a_read(bench: &Bench, address: u32) {
    assert_eq!(bench.memory.show(&picture(address)), Ok(true));
}

/// The buffer stays on the GPU, so the next frame needs no upload.
#[test]
fn many_pictures_need_no_write_back() {
    software_gpu::run("screen_image::many_pictures_need_no_write_back", |device| {
        let mut bench = Bench::new(device);
        for address in [FIRST, SECOND] {
            draw(&mut bench, address, &[], 0, 0xFF55_6677);
        }
        let [uploads, write_backs, _, openings] = counts(&bench);
        for frame in 0..6 {
            let address = [FIRST, SECOND][frame as usize % 2];
            draw(&mut bench, address, &BLENDING, frame * 40, 0x90AB_CDEF);
            assert_shows_without_a_read(&bench, address);
            assert_shows_without_a_read(&bench, address);
        }
        let [new_uploads, new_write_backs, _, new_openings] = counts(&bench);
        assert_eq!(
            [new_uploads, new_write_backs, new_openings],
            [uploads, write_backs, openings]
        );
        assert_shows(&bench, "the last picture", &picture(SECOND));
    });
}

type Change = fn(&mut Bench);

/// Each of these comes after a draw into the first buffer.
fn changes() -> Vec<(&'static str, Framebuffer, Change)> {
    let shown = picture(FIRST);
    let at = |address| Framebuffer {
        address: PhysAddr(address),
        ..shown
    };
    vec![
        ("one pixel later", at(FIRST + 4), |_| ()),
        ("a buffer without a draw", at(SECOND), |_| ()),
        ("the main RAM", at(0x0840_0000), |_| ()),
        (
            "a shorter line",
            Framebuffer {
                stride: 480,
                ..shown
            },
            |_| (),
        ),
        (
            "a different format",
            Framebuffer {
                format: PixelFormat::Rgba4444,
                ..shown
            },
            |_| (),
        ),
        ("a write of the CPU", shown, |bench| {
            bench.store(FIRST + 0x1230, &[0x1234_5678]);
        }),
        ("a read of the CPU", shown, |bench| {
            bench.memory.read::<4>(PhysAddr(FIRST)).unwrap();
        }),
        ("a buffer with 271 lines", shown, |bench| {
            // The first read writes the larger buffer to the memory.
            bench.memory.read::<4>(PhysAddr(FIRST)).unwrap();
            draw(bench, FIRST, &[scissor_end(479, 270)], 30, 0xFF11_2233);
        }),
        ("the depths in the last lines", shown, |bench| {
            let depths = 0x9E00_0000 | (FIRST + 0x8_7000) & 0xFF_FFFF;
            draw(bench, FIRST, &[depths, DEPTH_TEST_ON], 30, 0xFF11_2233);
        }),
        ("a second buffer in the first one", shown, |bench| {
            draw(bench, FIRST + 0x1_0000, &[], 30, 0xFF11_2233);
        }),
    ]
}

fn bench_after(device: &Device, change: Change) -> Bench {
    let mut bench = Bench::new(device);
    draw(&mut bench, FIRST, &[], 10, 0xFF00_00FF);
    change(&mut bench);
    bench
}

#[test]
fn all_other_pictures_come_from_the_memory() {
    software_gpu::run(
        "screen_image::all_other_pictures_come_from_the_memory",
        |device| {
            for (name, picture, change) in changes() {
                let mut bench = bench_after(device, change);
                let before = counts(&bench);
                assert_eq!(bench.memory.show(&picture), Ok(false), "{name}");
                assert_eq!(counts(&bench), before, "{name}");
                assert!(bench.screen.look(|_| ()).is_none(), "{name}");
                let mut reference = bench_after(device, change);
                for bench in [&mut bench, &mut reference] {
                    draw(bench, FIRST, &BLENDING, 60, 0x7F33_9911);
                }
                assert!(bench.save() == reference.save(), "{name}");
            }
        },
    );
}

/// `--picture` and a saved state read the memory. They need the same bytes after `show`.
#[test]
fn the_memory_has_the_same_bytes_after_a_shown_picture() {
    software_gpu::run(
        "screen_image::the_memory_has_the_same_bytes_after_a_shown_picture",
        |device| {
            let [shown, reference] = [true, false].map(|shows| {
                let mut bench = bench_after(device, |_| ());
                if shows {
                    assert_shows_without_a_read(&bench, FIRST);
                }
                let rgb = picture(FIRST).rgb(&bench.memory).unwrap();
                [rgb, bench.save()].concat()
            });
            assert!(shown == reference);
        },
    );
}
