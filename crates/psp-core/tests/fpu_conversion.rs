//! The results are from a real console. See docs/hardware/fpu.md, source 1.

mod fpu_program;
use fpu_program::*;

#[test]
fn the_fixed_conversions_ignore_the_rounding_mode() {
    // The value, and the results of round, trunc, ceil and floor.
    for (bits, expected) in [
        (0x3F000000, [0, 0, 1, 0]),
        (0x3FC00000, [2, 1, 2, 1]),
        (0x40200000, [2, 2, 3, 2]),
        (0xBF000000, [0, 0, 0, -1]),
        (0xC0200000, [-2, -2, -2, -3]),
        (0xC06CCCCD, [-4, -3, -3, -4]),
        (0x3EFFFFFF, [0, 0, 1, 0]),
        (0x000116C2, [0, 0, 1, 0]),
        (0x800116C2, [0, 0, 0, -1]),
        (0x4EFFFFFF, [0x7FFFFF80; 4]),
    ] {
        for mode in [NEAREST, ZERO, UP, DOWN] {
            for (function, value) in [ROUND_W, TRUNC_W, CEIL_W, FLOOR_W]
                .into_iter()
                .zip(expected)
            {
                assert_eq!(
                    run(mode, single(function), bits, 0) as i32,
                    value,
                    "{bits:08x}"
                );
            }
        }
    }
}

#[test]
fn cvt_w_uses_the_rounding_mode() {
    // The value, and the results for nearest, zero, up and down.
    for (bits, expected) in [
        (0x3FC00000, [2, 1, 2, 1]),
        (0x40200000, [2, 2, 3, 2]),
        (0xBFC00000, [-2, -1, -1, -2]),
        (0x4B7FFFFF, [0x00FFFFFF; 4]),
    ] {
        for (mode, value) in [NEAREST, ZERO, UP, DOWN].into_iter().zip(expected) {
            assert_eq!(
                run(mode, single(CVT_W), bits, 0) as i32,
                value,
                "{bits:08x}"
            );
        }
    }
}

#[test]
fn a_value_that_is_too_large_gives_the_nearest_integer() {
    for (bits, expected) in [
        (0x4F000000, i32::MAX),
        (0x7F800000, i32::MAX),
        (0xCF000000, i32::MIN),
        (0xCF000001, i32::MIN),
        (0xFF800000, i32::MIN),
        (0x7FC00000, i32::MAX),
        (0xFFC00000, i32::MAX),
    ] {
        for function in [ROUND_W, TRUNC_W, CEIL_W, FLOOR_W, CVT_W] {
            assert_eq!(
                run(NEAREST, single(function), bits, 0) as i32,
                expected,
                "{bits:08x}"
            );
        }
    }
}

#[test]
fn an_integer_becomes_a_float() {
    // The value, and the results for nearest, zero, up and down.
    for (value, expected) in [
        (0, [0; 4]),
        (-1, [0xBF800000; 4]),
        (16777217, [0x4B800000, 0x4B800000, 0x4B800001, 0x4B800000]),
        (-16777217, [0xCB800000, 0xCB800000, 0xCB800000, 0xCB800001]),
        (16777219, [0x4B800002, 0x4B800001, 0x4B800002, 0x4B800001]),
        (i32::MAX, [0x4F000000, 0x4EFFFFFF, 0x4F000000, 0x4EFFFFFF]),
        (i32::MIN, [0xCF000000; 4]),
    ] {
        for (mode, bits) in [NEAREST, ZERO, UP, DOWN].into_iter().zip(expected) {
            assert_eq!(run(mode, convert_word(), value as u32, 0), bits, "{value}");
        }
    }
}
