//! The numbers of the registers. See docs/hardware/video-decoder.md#register-groups

pub const RESET: u32 = 0;
/// The last macroblock that is complete.
pub const POSITION: u32 = 0x2;
pub const WINDOW: u32 = 0x111;
pub const MEMORY_MODE: u32 = 0x112;
/// A read gives the ready bit.
pub const INPUT_ADDRESS: u32 = 0x200;
pub const INPUT_BLOCKS: u32 = 0x201;
pub const INPUT_MODE: u32 = 0x202;
pub const INPUT_START: u32 = 0x203;
/// 1 after the last macroblock of a slice.
pub const IS_LAST: u32 = 0x336;
/// Not 0 after an error in the data of a slice.
pub const HAS_ERROR: u32 = 0x337;
/// A write starts the entropy decoding of the next macroblock.
pub const NEXT_MACROBLOCK: u32 = 0x33F;
pub const READER_MODE: u32 = 0x350;
pub const READER_COUNT: u32 = 0x360;
pub const READER_READY: u32 = 0x361;
pub const READER_RESULT: u32 = 0x362;
pub const READER_END: u32 = 0x363;
pub const FIRST_BYTE_READY: u32 = 0x370;
pub const FIRST_BYTE: u32 = 0x371;
/// The ready bit, and the size of the picture in macroblocks.
pub const SIZE: u32 = 0x400;
pub const LAYOUT: u32 = 0x401;
/// The addresses of the picture that the unit makes now.
pub const OUTPUT: u32 = 0x417;
pub const LAST_OUTPUT: u32 = 0x41A;

/// Bit 0 tells if a part of the unit can accept a macroblock.
pub fn is_ready_bit(number: u32) -> bool {
    matches!(
        number,
        0x300 | 0x301 | 0x330 | 0x331 | SIZE | 0x500 | 0x502 | 0x580 | 0x581
    )
}

/// Types, data for the neighbors, motion vectors and intra modes.
/// See docs/hardware/video-decoder.md#values-that-are-not-real
pub fn is_macroblock_value(number: u32) -> bool {
    matches!(
        number,
        0x302..=0x32F | 0x332 | 0x333 | NEXT_MACROBLOCK | 0x503..=0x52F | 0x582..=0x585 | 0x58F
    )
}

/// The program calculates these values for the hardware. The decoder has them from the stream.
pub fn is_for_hardware(number: u32) -> bool {
    matches!(
        number,
        0xEC..=0xEF
            | 0xFC
            | 0x300..=0x337
            | 0x402..=0x416
            | 0x430..=0x434
            | 0x436..=0x438
            | 0x43F..=0x44C
            | 0x450..=0x45C
            | 0x460..=0x46C
            | 0x470..=0x47C
            | 0x480..=0x482
            | 0x4FF..=0x547
            | 0x54F
            | 0x580..=0x585
    )
}
