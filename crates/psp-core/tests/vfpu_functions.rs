//! The special functions. The results are from our recording of a PSP-1001.
//! See docs/hardware/vfpu.md#special-functions.

#[path = "vfpu_recording/operands.rs"]
mod operands;
mod vfpu_program;

use operands::{Kind, operand};
use vfpu_program::*;

const VRCP: u32 = 0xD010_0000;
const VRSQ: u32 = 0xD011_0000;
const VEXP2: u32 = 0xD014_0000;
const VLOG2: u32 = 0xD015_0000;
const VSQRT: u32 = 0xD016_0000;
const VNRCP: u32 = 0xD018_0000;
const VREXP2: u32 = 0xD01C_0000;

const NEGATIVE_NAN: u32 = SIGN | NAN;
const MINUS_INFINITY: u32 = SIGN | INFINITY;
const DENORMAL: u32 = 0x007F_FFFF;

fn result(instruction: u32, s: u32) -> u32 {
    one(instruction, [s, 0, 0, 0])[0]
}

fn gives(instruction: u32, cases: &[(u32, u32)]) {
    for &(s, expected) in cases {
        let ours = result(instruction, s);
        assert_eq!(ours, expected, "{s:#010x} gives {ours:#010x}");
    }
}

/// Compares the first 16,384 random operands of two sections: numbers from 2^-15 to 2, and all
/// bits. The checksums are those of the recorded results.
fn agrees_with_the_console(instruction: u32, checksums: [u32; 2]) {
    let ours = [(0x3800_0000, 0x87FF_FFFF), (0, u32::MAX)].map(|(base, mask)| {
        (0..0x4000)
            .map(|number| result(instruction, operand(Kind::Random, base, mask, number)))
            .fold(0_u32, |sum, bits| {
                (sum.rotate_left(5) ^ bits).wrapping_mul(0x9E37_79B1)
            })
    });
    assert_eq!(ours, checksums, "{ours:#010x?}");
}

#[test]
fn a_reciprocal_has_the_bits_of_the_console() {
    agrees_with_the_console(VRCP, [0x0D93_0F5A, 0x1661_BED6]);
    agrees_with_the_console(VNRCP, [0xDD5A_1369, 0xEC0F_4036]);
}

#[test]
fn a_root_has_the_bits_of_the_console() {
    agrees_with_the_console(VSQRT, [0x5035_5FA1, 0x60AC_5B21]);
    agrees_with_the_console(VRSQ, [0x7ECC_92B6, 0x87A3_8C3B]);
}

#[test]
fn a_reciprocal_of_a_special_number() {
    let cases = [
        (0, INFINITY),
        (SIGN, MINUS_INFINITY),
        (DENORMAL, INFINITY),
        (INFINITY, 0),
        (MINUS_INFINITY, SIGN),
        (0x7FFF_FFFF, NAN),
        (0xFFC0_0000, NEGATIVE_NAN),
        (ONE, ONE),
        (0x0080_0000, 0x7E80_0000),
        // The result is too small for a normal number.
        (0x7F00_0000, 0),
        (0xFF7F_FFFF, SIGN),
    ];
    gives(VRCP, &cases);
    gives(VNRCP, &cases.map(|(s, expected)| (s, expected ^ SIGN)));
}

#[test]
fn a_root_of_a_special_number() {
    gives(
        VSQRT,
        &[
            (0, 0),
            (SIGN, 0),
            (SIGN | DENORMAL, 0),
            (INFINITY, INFINITY),
            (MINUS_INFINITY, NAN),
            (0x8080_0000, NAN),
            (0xFFC0_0000, NAN),
            (0x0080_0000, 0x2000_0000),
        ],
    );
}

#[test]
fn a_reciprocal_root_of_a_special_number() {
    gives(
        VRSQ,
        &[
            (0, INFINITY),
            (SIGN | DENORMAL, MINUS_INFINITY),
            (INFINITY, 0),
            (MINUS_INFINITY, NEGATIVE_NAN),
            (0x8080_0000, NEGATIVE_NAN),
            (0xFFC0_0000, NEGATIVE_NAN),
            (NAN, NAN),
            (0x0080_0000, 0x5F00_0000),
        ],
    );
}

/// The results of the console test `prefix_sat`, for `vrcp` of these numbers.
const PLAIN: [f32; 4] = [1.5, -2.5, 3.5, -4.5];
const X: u32 = 0x3F2A_AAA8;
const Y: u32 = 0xBECC_CCCC;
const Z: u32 = 0x3E92_4924;
const W: u32 = 0xBE63_8E38;

#[test]
fn only_the_last_lane_uses_the_first_lane_of_the_prefixes() {
    let s = numbers(PLAIN);
    for (prefix, last) in [
        (vpfxs(0xE4), W),
        (vpfxs(0x1_00E4), W ^ SIGN),
        (vpfxs(0x01E4), W ^ SIGN),
        (vpfxs(0x10E6), 0x3F00_0000),
        // A lane outside the single value.
        (CONSUMED[0], 0),
        (vpfxd(1), 0),
        (vpfxd(0x800), W),
        (vpfxd(0x100), OLD),
    ] {
        let results = one_with(&[prefix], VRCP | QUAD, s);
        assert_eq!(results, [X, Y, Z, last], "{prefix:#010x}");
    }
}

#[test]
fn a_short_vector_uses_the_prefixes_in_its_last_lane() {
    let s = numbers(PLAIN);
    let negative = [vpfxs(0x1_00E4)];
    let results = [SINGLE, PAIR, TRIPLE].map(|size| one_with(&negative, VRCP | size, s));
    assert_eq!(results[0], [X ^ SIGN, OLD, OLD, OLD]);
    assert_eq!(results[1], [X, Y ^ SIGN, OLD, OLD]);
    assert_eq!(results[2], [X, Y, Z ^ SIGN, OLD]);
}

#[test]
fn a_function_that_changes_a_sign_stops_with_a_prefix_s() {
    let stops_with = |prefix, instruction| {
        let mut vfpu = numbered_floats();
        run(&mut vfpu, &[prefix]);
        stops(&mut vfpu, instruction | 4 << 8)
    };
    for instruction in [VNRCP, VREXP2] {
        assert!(stops_with(vpfxs(0x1_00E4), instruction));
        assert!(!stops_with(vpfxd(1), instruction));
    }
}

#[test]
fn a_result_can_replace_the_operand_but_not_a_part_of_it() {
    let mut vfpu = numbered_floats();
    set_column(&mut vfpu, 0, numbers(PLAIN));
    run(&mut vfpu, &[VRCP | QUAD]);
    assert_eq!(column(&mut vfpu, 0), [X, Y, Z, W]);
    // R000 and C000 have one common register.
    assert!(stops(&mut vfpu, VRCP | QUAD | 1 << 5));
}

#[test]
fn a_power_and_a_logarithm_have_the_bits_of_the_console() {
    agrees_with_the_console(VEXP2, [0x1907_F2C0, 0xC513_F6FB]);
    agrees_with_the_console(VREXP2, [0x2E2C_2F11, 0xBB8C_ADC0]);
    agrees_with_the_console(VLOG2, [0xF53E_F2D6, 0x3B8B_EEDD]);
}

#[test]
fn a_power_of_a_special_number() {
    let cases = [
        (0, ONE),
        (SIGN | DENORMAL, ONE),
        (0x8080_0000, 0x3F7F_FFFC),
        (INFINITY, INFINITY),
        (MINUS_INFINITY, 0),
        (0xFFC0_0000, NAN),
        (0xBF80_0000, 0x3EFF_FFFC),
        // 127.99999, 128 and -126
        (0x42FF_FFFF, 0x7F7F_FFA4),
        (0x4300_0000, INFINITY),
        (0xC2FC_0000, 0),
        (0x4B80_0000, INFINITY),
        (0xFF7F_FFFF, 0),
    ];
    gives(VEXP2, &cases);
    gives(VREXP2, &cases.map(|(s, expected)| (s ^ SIGN, expected)));
}

#[test]
fn a_logarithm_of_a_special_number() {
    gives(
        VLOG2,
        &[
            (0, MINUS_INFINITY),
            (SIGN | DENORMAL, MINUS_INFINITY),
            (0x8080_0000, NAN),
            (INFINITY, INFINITY),
            (MINUS_INFINITY, NAN),
            (0xFFC0_0000, NAN),
            (ONE, 0),
            // The largest number below 1
            (0x3F7F_FFFF, SIGN),
            (0x3F00_0001, 0xBF7F_FE00),
            (0x0080_0000, 0xC2FC_0000),
            (0x7F7F_FFFF, 0x42FF_FFFE),
        ],
    );
}
