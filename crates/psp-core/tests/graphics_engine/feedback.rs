//! A texture or a palette that reads the pixels of an earlier draw in the same list.

use super::{
    recorder::{Call, Recorder},
    *,
};

const DRAW: u32 = 0x0400_0001;
const DEPTH_TEST_ON: u32 = 0x2300_0001;
/// The buffers have 480 x 272 pixels and a stride of 512. The color buffer has 32 bits.
const TARGET: [u32; 9] = [
    BASE,
    0x0100_2000,
    // Through mode, with texture coordinates and positions of 16 bits.
    0x1280_0102,
    0x9C00_1000,
    0x9D04_0200,
    0x9E10_0000,
    0x9F04_0200,
    0xD200_0003,
    0xD500_0000 | 271 << 10 | 479,
];
const COLOR_END: u32 = 0x0400_1000 + (271 * 512 + 480) * 4;
const DEPTH_END: u32 = 0x0410_0000 + (271 * 512 + 480) * 2;

/// Selects a texture of 32 bits. The sizes are powers of 2.
fn texture(level: u32, address: u32, width: u32, height: u32) -> Vec<u32> {
    vec![
        0x1E00_0001,
        0xC300_0003,
        0xC200_0000 | level << 16,
        (0xA0 + level) << 24 | address & 0xFF_FFFF,
        (0xA8 + level) << 24 | (address >> 24) << 16 | 1 << width,
        (0xB8 + level) << 24 | height << 8 | width,
    ]
}

/// Draws one time without a texture and one time after these commands.
/// Returns true if the pixels go to the memory between the two.
fn writes_back(before: &[u32], between: &[u32]) -> bool {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
    let mut bench = Bench::with_engine(engine);
    let list = [&TARGET, before, &[DRAW], between, &[DRAW, END]].concat();
    bench.run(&list).unwrap();
    let calls = recorder.take();
    match calls[..] {
        [Call::Draw { .. }, Call::Draw { .. }, Call::WriteBack] => false,
        [
            Call::Draw { .. },
            Call::WriteBack,
            Call::Draw { .. },
            Call::WriteBack,
        ] => true,
        _ => panic!("{calls:?}"),
    }
}

#[test]
fn a_texture_sees_the_color_buffer() {
    let cases = [
        (0x0400_1000, 3, true),
        (COLOR_END - 16, 3, true),
        (COLOR_END, 3, false),
        // 32 pixels in each line. 32 lines end at the color buffer, and 64 lines do not.
        (0x0400_0000, 5, false),
        (0x0400_0000, 6, true),
        (0x0810_0000, 3, false),
        // The second range shows 0x04001000 at 0x04201600. This texture ends before it or after it.
        (0x041F_F000, 6, false),
        (0x041F_F000, 7, true),
    ];
    for (address, height, expected) in cases {
        let actual = writes_back(&[], &texture(0, address, 5, height));
        assert_eq!(actual, expected, "{address:#x}, height {height}");
    }
}

#[test]
fn a_texture_sees_the_depth_buffer() {
    let at_end = texture(0, DEPTH_END - 16, 3, 3);
    assert!(writes_back(&[DEPTH_TEST_ON], &at_end));
    assert!(!writes_back(&[], &at_end), "without a depth test");
    assert!(!writes_back(&[DEPTH_TEST_ON], &texture(0, DEPTH_END, 3, 3)));
}

#[test]
fn the_clear_mode_can_change_the_depth_buffer() {
    let between = [vec![0xD300_0000], texture(0, 0x0410_0000, 3, 3)].concat();
    assert!(writes_back(&[0xD300_0401], &between));
    assert!(!writes_back(&[0xD300_0101], &between), "only the color");
}

#[test]
fn each_level_of_a_texture_can_read_the_pixels() {
    let mut levels = texture(0, 0x0810_0000, 3, 3);
    levels.extend(texture(1, 0x0400_1000, 3, 3));
    assert!(writes_back(&[], &levels));
    levels.push(0xC200_0000);
    assert!(!writes_back(&[], &levels), "the level is not in use");
}

/// A load of palettes that have 32 bytes for each block.
fn palette(address: u32, blocks: u32) -> [u32; 3] {
    [
        0xB000_0000 | address & 0xFF_FFFF,
        0xB100_0000 | (address >> 24) << 16,
        0xC400_0000 | blocks,
    ]
}

/// Each write-back waits for the GPU, so a load must not make one without a reason.
#[test]
fn a_palette_load_sees_only_the_changed_buffers() {
    let cases = [
        (0x0810_0000, 32, false),
        (0x0400_1000, 1, true),
        (0x0400_0FE0, 1, false),
        (0x0400_0FE0, 2, true),
        (0x0400_1000, 0, false),
        (COLOR_END - 32, 1, true),
        (COLOR_END, 32, false),
        // A load stops after 1024 bytes.
        (0x0400_0C00, 63, false),
        (DEPTH_END - 32, 1, false),
    ];
    for (address, blocks, expected) in cases {
        let actual = writes_back(&[], &palette(address, blocks));
        assert_eq!(actual, expected, "{address:#x}, {blocks} blocks");
    }
    assert!(writes_back(&[DEPTH_TEST_ON], &palette(DEPTH_END - 32, 1)));
}

#[test]
fn the_clear_mode_does_not_read_a_texture() {
    let mut commands = texture(0, 0x0400_1000, 3, 3);
    commands.push(0xD300_0101);
    assert!(!writes_back(&[], &commands));
}
