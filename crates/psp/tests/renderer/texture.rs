//! These tests do not use the GPU. All textures are invented.

use psp::renderer::texture::Source;
use psp_core::{
    address::PhysAddr,
    fault::Fault,
    graphics_engine::state::{Palette, TextureLevel},
    memory::Memory,
    screen::PixelFormat,
};

const START: PhysAddr = PhysAddr(0x0800_1000);

fn memory(bytes: &[u8]) -> Memory {
    let mut memory = Memory::new([0; 0x1000]);
    memory
        .slice_mut(START, bytes.len())
        .unwrap()
        .copy_from_slice(bytes);
    memory
}

fn level(width: u32, height: u32, stride: u32) -> TextureLevel {
    TextureLevel {
        address: START,
        stride,
        width,
        height,
    }
}

const PALETTE: Palette = Palette {
    address: PhysAddr(0),
    format: PixelFormat::Rgba8888,
    shift: 0,
    mask: 0xFF,
    start: 0,
};

/// Each color of 32 bits is (index, 1, 2, 3).
fn colors() -> [u8; 1024] {
    let mut colors = [0; 1024];
    for (index, color) in colors.as_chunks_mut().0.iter_mut().enumerate() {
        *color = [index as u8, 1, 2, 3];
    }
    colors
}

fn read(format: u32, level: TextureLevel, bytes: &[u8]) -> Vec<[u8; 4]> {
    read_with(format, false, level, PALETTE, bytes)
}

fn read_with(
    format: u32,
    is_swizzled: bool,
    level: TextureLevel,
    palette: Palette,
    bytes: &[u8],
) -> Vec<[u8; 4]> {
    let source = Source {
        format,
        is_swizzled,
        level,
        palette,
        palette_level: 0,
        colors: &colors(),
    };
    let memory = memory(bytes);
    let texels = source.read(&memory).unwrap().decode();
    assert_eq!(texels.rgba.len() as u32, texels.width * texels.height * 4);
    texels.rgba.as_chunks().0.to_vec()
}

/// The red values, which are the indexes.
fn indexes(texels: &[[u8; 4]]) -> Vec<u8> {
    texels.iter().map(|texel| texel[0]).collect()
}

#[test]
fn the_color_formats_are_the_pixel_formats() {
    // Two pixels in each line, and a line has 16 bytes.
    let line = |pixels: &[u16]| {
        let mut line: Vec<u8> = pixels
            .iter()
            .flat_map(|pixel| pixel.to_le_bytes())
            .collect();
        line.resize(16, 0xEE);
        line
    };
    let bytes = [line(&[0x001F, 0x07E0]), line(&[0xF800, 0x8000])].concat();
    let expected = [
        [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [0, 0, 132, 255],
        ],
        [
            [255, 0, 0, 0],
            [0, 255, 8, 0],
            [0, 0, 247, 255],
            [0, 0, 0, 255],
        ],
        [
            [255, 17, 0, 0],
            [0, 238, 119, 0],
            [0, 0, 136, 255],
            [0, 0, 0, 136],
        ],
    ];
    for (format, expected) in expected.into_iter().enumerate() {
        assert_eq!(
            read(format as u32, level(2, 2, 8), &bytes),
            expected,
            "{format}"
        );
    }
    let bytes: Vec<u8> = (0..32).collect();
    let expected = [
        [0, 1, 2, 3],
        [4, 5, 6, 7],
        [16, 17, 18, 19],
        [20, 21, 22, 23],
    ];
    assert_eq!(read(3, level(2, 2, 4), &bytes), expected);
}

#[test]
fn an_index_selects_a_color_of_the_palette() {
    let bytes = [0x21, 0x43, 0x65, 0x87];
    let expected: [(u32, u32, &[u8]); 4] = [
        // The low 4 bits come first.
        (4, 32, &[1, 2, 3, 4, 5, 6, 7, 8]),
        (5, 16, &[0x21, 0x43, 0x65, 0x87]),
        (6, 8, &[0x21, 0x65]),
        (7, 4, &[0x21]),
    ];
    for (format, stride, expected) in expected {
        let texels = read(format, level(expected.len() as u32, 1, stride), &bytes);
        assert_eq!(indexes(&texels), expected, "{format}");
        assert_eq!(texels[0][1..], [1, 2, 3]);
    }
}

#[test]
fn the_palette_changes_the_index() {
    let bytes = 0x0000_1234_u32.to_le_bytes();
    let index = |shift, mask, start| {
        let palette = Palette {
            shift,
            mask,
            start,
            ..PALETTE
        };
        indexes(&read_with(7, false, level(1, 1, 4), palette, &bytes))[0]
    };
    assert_eq!(index(0, 0xFF, 0), 0x34);
    assert_eq!(index(8, 0xFF, 0), 0x12);
    assert_eq!(index(4, 0x0F, 0), 0x03);
    assert_eq!(index(0, 0x0F, 0x80), 0x84);
    // The GE does not add the start, and a color of 32 bits has only 256 places.
    assert_eq!(index(0, 0xFF, 0x30), 0x34);
    assert_eq!(index(0, 0x0F, 0x1F0), 0xF4);
}

#[test]
fn a_palette_of_16_bits_has_512_places() {
    let palette = Palette {
        format: PixelFormat::Rgba4444,
        start: 0x100,
        ..PALETTE
    };
    // Place 0x102 is the color (129, 1, 2, 3), so its low 16 bits are 0x0181.
    let texels = read_with(5, false, level(1, 1, 16), palette, &[2]);
    assert_eq!(texels, [[0x11, 0x88, 0x11, 0]]);
}

/// A block has 16 bytes in each of its 8 lines.
#[test]
fn a_swizzled_texture_has_blocks() {
    // 8 lines of 32 bytes are two blocks, and then two blocks for the next lines.
    let bytes: Vec<u8> = (0..512_u32).map(|at| (at / 16) as u8).collect();
    let texels = indexes(&read_with(5, true, level(32, 16, 32), PALETTE, &bytes));
    for (x, y, block, line) in [(0, 0, 0, 0), (15, 7, 0, 7), (16, 0, 1, 0), (31, 9, 3, 1)] {
        assert_eq!(texels[y * 32 + x], block * 8 + line, "({x}, {y})");
    }
    // A texture that is smaller than a block, with 4 bits.
    let bytes: Vec<u8> = (0..128).collect();
    let texels = indexes(&read_with(4, true, level(4, 4, 32), PALETTE, &bytes));
    assert_eq!(texels, [0, 0, 1, 0, 0, 1, 1, 1, 0, 2, 1, 2, 0, 3, 1, 3]);
}

#[test]
fn a_line_has_a_multiple_of_16_bytes() {
    let bytes: Vec<u8> = (0..64).collect();
    let second_line = |stride| indexes(&read(5, level(1, 2, stride), &bytes))[1];
    assert_eq!(second_line(16), 16);
    assert_eq!(second_line(47), 32);
    // A smaller stride operates as 16 bytes only if it is 0 after the rounding.
    assert_eq!(second_line(0), 16);
    assert_eq!(second_line(15), 16);
    assert_eq!(second_line(0x800 + 32), 32);
}

/// The GE uses only 9 bits of a texel coordinate.
#[test]
fn a_texture_has_no_more_than_512_texels() {
    let source = Source {
        format: 5,
        is_swizzled: false,
        level: level(1024, 1024, 1024),
        palette: PALETTE,
        palette_level: 0,
        colors: &colors(),
    };
    let texels = source.read(&memory(&[])).unwrap().decode();
    assert_eq!((texels.width, texels.height), (512, 512));
}

/// Four lines with the color numbers 0 to 3, and then color 0 and color 1.
const fn block(first: u16, second: u16) -> [u8; 8] {
    let (first, second) = (first.to_le_bytes(), second.to_le_bytes());
    let line = 0b1110_0100;
    [
        line, line, line, line, first[0], first[1], second[0], second[1],
    ]
}

#[test]
fn dxt1_has_blocks_with_two_colors() {
    // Red is in the high bits. The low bits of a color stay 0.
    let four_colors = read(8, level(4, 4, 4), &block(0xF800, 0x001F));
    let line = [
        [248, 0, 0, 255],
        [0, 0, 248, 255],
        [165, 0, 82, 255],
        [82, 0, 165, 255],
    ];
    assert_eq!(four_colors, [line; 4].concat());
    let three_colors = read(8, level(4, 4, 4), &block(0x001F, 0xF800));
    let line = [
        [0, 0, 248, 255],
        [248, 0, 0, 255],
        [124, 0, 124, 255],
        [0, 0, 0, 0],
    ];
    assert_eq!(three_colors, [line; 4].concat());
}

#[test]
fn a_compressed_texture_has_lines_of_blocks() {
    let blocks: Vec<u8> = [8, 16, 24, 32]
        .into_iter()
        // All texels have the first color.
        .flat_map(|color| [[0; 4], [0, color, 0, 0]].concat())
        .collect();
    // The switch for swizzled textures has no effect.
    for is_swizzled in [false, true] {
        let texels = read_with(8, is_swizzled, level(8, 8, 8), PALETTE, &blocks);
        let red = indexes(&texels);
        assert_eq!([red[0], red[7], red[56], red[63]], [8, 16, 24, 32]);
    }
}

#[test]
fn dxt3_has_4_bits_of_alpha() {
    let bytes = [
        &block(0xF800, 0x001F)[..],
        &[0x10, 0x32, 0xFF, 0xFF, 0, 0, 0x54, 0x76],
    ]
    .concat();
    let texels = read(9, level(4, 4, 4), &bytes);
    let alpha: Vec<u8> = texels.iter().map(|texel| texel[3]).collect();
    let expected = [
        [0x00, 0x10, 0x20, 0x30],
        [0xF0; 4],
        [0; 4],
        [0x40, 0x50, 0x60, 0x70],
    ];
    assert_eq!(alpha, expected.concat());
    assert_eq!(texels[2][..3], [165, 0, 82]);
}

#[test]
fn dxt5_calculates_alpha_from_two_values() {
    let alpha = |first, second| {
        // The alpha numbers 0 to 7, two times.
        let numbers = 0o7654_3210_7654_3210_u64.to_le_bytes();
        let bytes = [&block(0, 0)[..], &numbers[..6], &[first, second]].concat();
        let texels = read(10, level(4, 4, 4), &bytes);
        let alpha: Vec<u8> = texels.iter().map(|texel| texel[3]).collect();
        assert_eq!(alpha[..8], alpha[8..]);
        alpha[..8].to_vec()
    };
    assert_eq!(alpha(210, 0), [210, 0, 180, 150, 120, 90, 60, 30]);
    assert_eq!(alpha(0, 200), [0, 200, 40, 80, 120, 160, 0, 255]);
}

#[test]
fn an_unknown_format_and_an_address_outside_the_memory_are_faults() {
    let read = |format, level| {
        let source = Source {
            format,
            is_swizzled: false,
            level,
            palette: PALETTE,
            palette_level: 0,
            colors: &colors(),
        };
        source.read(&memory(&[])).err()
    };
    let unknown = Fault::Unsupported {
        device: "renderer",
        what: "the texture format",
        value: 11,
    };
    assert_eq!(read(11, level(1, 1, 16)), Some(unknown));
    let address = PhysAddr(0x0A00_0000 - 16);
    let outside = TextureLevel {
        address,
        ..level(16, 2, 16)
    };
    assert_eq!(read(5, outside), Some(Fault::Unmapped(address)));
    // The end of the last line is not in the texture.
    let short = TextureLevel {
        address,
        ..level(16, 1, 32)
    };
    assert_eq!(read(5, short), None);
}

#[test]
fn a_compressed_texture_without_a_stride_has_16_bytes_in_a_line() {
    // A line of texels has 32 texels of 4 bits or 16 texels of 8 bits.
    for (format, block_size, blocks) in [(8, 8, 8), (9, 16, 4)] {
        let mut bytes = vec![0; 256];
        bytes[blocks * block_size + 5] = 0x40;
        let texels = read(format, level(4, 8, 0), &bytes);
        assert_eq!(indexes(&texels)[16], 0x40, "{format}");
    }
}

/// A picture can be smaller than its texture. See docs/hardware/graphics-memory.md#second-range
#[test]
fn a_texture_continues_after_the_end_of_the_graphics_memory() {
    let mut memory = Memory::new([0; 0x1000]);
    let mut fill = |address, value| memory.slice_mut(PhysAddr(address), 64).unwrap().fill(value);
    fill(0x0420_0000 - 64, 1);
    fill(0x0400_0600, 2);
    // The end is in the middle of a block of 8 lines.
    for is_swizzled in [false, true] {
        let source = Source {
            format: 5,
            is_swizzled,
            level: TextureLevel {
                address: PhysAddr(0x0420_0000 - 64),
                ..level(16, 8, 16)
            },
            palette: PALETTE,
            palette_level: 0,
            colors: &colors(),
        };
        let texels = source.read(&memory).unwrap().decode();
        let expected = [[1; 64], [2; 64]].concat();
        assert_eq!(indexes(texels.rgba.as_chunks().0), expected);
    }
}
