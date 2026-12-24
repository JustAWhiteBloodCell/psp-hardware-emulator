//! The results are from a real console. See docs/hardware/fpu.md, source 1.

mod fpu_program;
use fpu_program::*;

#[test]
fn round_to_nearest() {
    check_arithmetic(
        NEAREST,
        &[
            [
                0x3F800000, 0x33800000, 0x3F800000, 0x3F7FFFFF, 0x33800000, 0x4B800000,
            ],
            [
                0x3F800000, 0x33C00000, 0x3F800001, 0x3F7FFFFE, 0x33C00000, 0x4B2AAAAB,
            ],
            [
                0x3F8CCCCD, 0x3F8CCCCD, 0x400CCCCD, 0x00000000, 0x3F9AE148, 0x3F800000,
            ],
            [
                0xBF800000, 0x40400000, 0x40000000, 0xC0800000, 0xC0400000, 0xBEAAAAAB,
            ],
            [
                0x7F7FFFFF, 0x7F7FFFFF, 0x7F800000, 0x00000000, 0x7F800000, 0x3F800000,
            ],
        ],
    );
}

#[test]
fn round_toward_zero() {
    check_arithmetic(
        ZERO,
        &[
            [
                0x3F800000, 0x33C00000, 0x3F800000, 0x3F7FFFFE, 0x33C00000, 0x4B2AAAAA,
            ],
            [
                0xBF800000, 0x40400000, 0x40000000, 0xC0800000, 0xC0400000, 0xBEAAAAAA,
            ],
            [
                0x7F7FFFFF, 0x7F7FFFFF, 0x7F7FFFFF, 0x00000000, 0x7F7FFFFF, 0x3F800000,
            ],
        ],
    );
}

#[test]
fn round_up() {
    check_arithmetic(
        UP,
        &[
            [
                0x3F800000, 0x33800000, 0x3F800001, 0x3F7FFFFF, 0x33800000, 0x4B800000,
            ],
            [
                0x3F800000, 0x33C00000, 0x3F800001, 0x3F7FFFFF, 0x33C00000, 0x4B2AAAAB,
            ],
            [
                0x3F8CCCCD, 0x3F8CCCCD, 0x400CCCCD, 0x00000000, 0x3F9AE149, 0x3F800000,
            ],
            [
                0xBF800000, 0x40400000, 0x40000000, 0xC0800000, 0xC0400000, 0xBEAAAAAA,
            ],
            [
                0x7F7FFFFF, 0x7F7FFFFF, 0x7F800000, 0x00000000, 0x7F800000, 0x3F800000,
            ],
        ],
    );
}

#[test]
fn round_down() {
    check_arithmetic(
        DOWN,
        &[
            [
                0xBF800000, 0x33800000, 0xBF7FFFFF, 0xBF800001, 0xB3800000, 0xCB800000,
            ],
            [
                0x3F8CCCCD, 0x3F8CCCCD, 0x400CCCCD, 0x80000000, 0x3F9AE148, 0x3F800000,
            ],
            [
                0xBF800000, 0x40400000, 0x40000000, 0xC0800000, 0xC0400000, 0xBEAAAAAB,
            ],
            [
                0x7F7FFFFF, 0x7F7FFFFF, 0x7F7FFFFF, 0x80000000, 0x7F7FFFFF, 0x3F800000,
            ],
        ],
    );
}

#[test]
fn infinity_zero_and_nan() {
    check_arithmetic(
        NEAREST,
        &[
            [
                0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x7FC00000,
            ],
            [
                0x80000000, 0x00000000, 0x00000000, 0x80000000, 0x80000000, 0x7FC00000,
            ],
            [
                0x7F800000, 0x7F800000, 0x7F800000, 0x7FC00000, 0x7F800000, 0x7FC00000,
            ],
            [
                0xFF800000, 0x7F800000, 0x7FC00000, 0xFF800000, 0xFF800000, 0x7FC00000,
            ],
            [
                0x7F800000, 0x00000000, 0x7F800000, 0x7F800000, 0x7FC00000, 0x7F800000,
            ],
            [
                0x00000000, 0xFF800000, 0xFF800000, 0x7F800000, 0x7FC00000, 0x80000000,
            ],
            [
                0x3F800000, 0x00000000, 0x3F800000, 0x3F800000, 0x00000000, 0x7F800000,
            ],
        ],
    );
}

#[test]
fn a_nan_operand_keeps_its_sign_and_payload() {
    check_arithmetic(
        NEAREST,
        &[
            [
                0xFFC00000, 0x3F800000, 0xFFC00000, 0xFFC00000, 0xFFC00000, 0xFFC00000,
            ],
            [
                0x7F800001, 0x3F800000, 0x7FC00001, 0x7FC00001, 0x7FC00001, 0x7FC00001,
            ],
            [
                0x3F800000, 0xFFC00000, 0xFFC00000, 0xFFC00000, 0xFFC00000, 0xFFC00000,
            ],
            [
                0x7FC00000, 0xFFC00000, 0x7FC00000, 0x7FC00000, 0x7FC00000, 0x7FC00000,
            ],
        ],
    );
}

#[test]
fn denormal_operands_and_results() {
    check_arithmetic(
        NEAREST,
        &[
            [
                0x007FFFFF, 0x00000001, 0x00800000, 0x007FFFFE, 0x00000000, 0x4AFFFFFE,
            ],
            [
                0x00800001, 0x00800000, 0x01000000, 0x00000001, 0x00000000, 0x3F800001,
            ],
            [
                0x00FFFFFF, 0x3F000000, 0x3F000000, 0xBF000000, 0x00800000, 0x017FFFFF,
            ],
            [
                0x00800001, 0x3F000000, 0x3F000000, 0xBF000000, 0x00400000, 0x01000001,
            ],
            [
                0x3F7FFFFF, 0x7E800000, 0x7E800000, 0xFE800000, 0x7E7FFFFF, 0x00800000,
            ],
        ],
    );
    check_arithmetic(
        UP,
        &[
            [
                0x007FFFFF, 0x00000001, 0x00800000, 0x007FFFFE, 0x00000001, 0x4AFFFFFE,
            ],
            [
                0x00400000, 0x4B800000, 0x4B800001, 0xCB7FFFFF, 0x0C000000, 0x00000001,
            ],
        ],
    );
}

#[test]
fn the_flush_bit_removes_a_tiny_result() {
    check_arithmetic(
        FLUSH | NEAREST,
        &[
            [
                0x007FFFFF, 0x00000001, 0x00800000, 0x00000000, 0x00000000, 0x4AFFFFFE,
            ],
            [
                0x80400000, 0x3F800000, 0x3F800000, 0xBF800000, 0x80000000, 0x80000000,
            ],
            [
                0x00FFFFFF, 0x3F000000, 0x3F000000, 0xBF000000, 0x00000000, 0x017FFFFF,
            ],
            [
                0x3F7FFFFF, 0x7E800000, 0x7E800000, 0xFE800000, 0x7E7FFFFF, 0x00000000,
            ],
        ],
    );
    check_arithmetic(
        FLUSH | UP,
        &[[
            0x00800001, 0x00800000, 0x01000001, 0x00000000, 0x00000000, 0x3F800001,
        ]],
    );
}

/// This rule is from source 2, not from a console.
#[test]
fn the_flush_bit_keeps_a_result_that_24_bits_round_to_a_normal_number() {
    let instruction = single(MUL);
    let (a, b) = (0x3F80_0001, 0x007F_FFFF); // The product is just below 2^-126.
    assert_eq!(run(FLUSH | NEAREST, instruction, a, b), 0x0080_0000);
    assert_eq!(run(FLUSH | ZERO, instruction, a, b), 0);
}

#[test]
fn the_flush_bit_keeps_a_denormal_when_the_other_operand_is_zero() {
    check_arithmetic(
        FLUSH | NEAREST,
        &[
            [
                0x00000001, 0x00000000, 0x00000001, 0x00000001, 0x00000000, 0x7F800000,
            ],
            [
                0x00000000, 0x00400000, 0x00400000, 0x80400000, 0x00000000, 0x00000000,
            ],
        ],
    );
}

#[test]
fn square_root() {
    for (mode, bits, expected) in [
        (NEAREST, 0x40000000, 0x3FB504F3),
        (UP, 0x40000000, 0x3FB504F4),
        (NEAREST, 0x3F8CCCCD, 0x3F863F5E),
        (UP, 0x3F8CCCCD, 0x3F863F5F),
        (NEAREST, 0x7F7FFFFF, 0x5F7FFFFF),
        (UP, 0x7F7FFFFF, 0x5F800000),
        (FLUSH, 0x00000001, 0x1A3504F3),
        (NEAREST, 0x007FFFFF, 0x1FFFFFFF),
        (NEAREST, 0x80000000, 0x80000000),
        (NEAREST, 0x7F800000, 0x7F800000),
        (NEAREST, 0xBF800000, 0x7FC00000),
        (NEAREST, 0xFF800000, 0x7FC00000),
        (NEAREST, 0xFFC00000, 0xFFC00000),
        (NEAREST, 0x7F800001, 0x7FC00001),
    ] {
        assert_eq!(run(mode, single(SQRT), bits, 0), expected, "{bits:08x}");
    }
}

#[test]
fn abs_mov_and_neg_change_only_the_sign_bit() {
    for (function, bits, expected) in [
        (ABS, 0x80000001, 0x00000001),
        (ABS, 0x807FFFFF, 0x007FFFFF),
        (MOV, 0x80000001, 0x80000001),
        (NEG, 0x00000001, 0x80000001),
        (NEG, 0x80800000, 0x00800000),
    ] {
        assert_eq!(run(FLUSH, single(function), bits, 0), expected);
    }
}
