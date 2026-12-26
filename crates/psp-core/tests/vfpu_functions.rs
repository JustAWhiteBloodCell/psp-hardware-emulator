//! The special functions. The results are from our recording of a PSP-1001. The four operands of
//! `PLAIN` are from the console test `prefix_sat` of pspautotests.
//! See docs/hardware/vfpu.md#special-functions.

#[path = "vfpu_recording/operands.rs"]
mod operands;
mod vfpu_program;

use operands::{Kind, operand};
use vfpu_program::*;

const VRCP: u32 = 0xD010_0000;
const VRSQ: u32 = 0xD011_0000;
const VSIN: u32 = 0xD012_0000;
const VCOS: u32 = 0xD013_0000;
const VEXP2: u32 = 0xD014_0000;
const VLOG2: u32 = 0xD015_0000;
const VSQRT: u32 = 0xD016_0000;
const VASIN: u32 = 0xD017_0000;
const VNRCP: u32 = 0xD018_0000;
const VNSIN: u32 = 0xD01A_0000;
const VREXP2: u32 = 0xD01C_0000;
const VROT: u32 = 0xF3A0_0000;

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
    for instruction in [VNRCP, VNSIN, VREXP2] {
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

#[test]
fn an_angle_has_the_bits_of_the_console() {
    agrees_with_the_console(VSIN, [0x77D3_3076, 0xB519_9BDC]);
    agrees_with_the_console(VCOS, [0xE82D_DBB9, 0x05CA_F647]);
    agrees_with_the_console(VNSIN, [0x9E57_5928, 0x48D4_3AE2]);
    agrees_with_the_console(VASIN, [0x6969_7AE9, 0x459C_29DB]);
}

#[test]
fn a_sine_of_a_special_number() {
    let cases = [
        (0, 0),
        (SIGN, SIGN),
        (SIGN | DENORMAL, SIGN),
        (0x0080_0000, 0),
        (INFINITY, NAN),
        (MINUS_INFINITY, NEGATIVE_NAN),
        (0xFFC0_0000, NEGATIVE_NAN),
        // 1, 2, -2 and 3 quarters of a circle
        (ONE, ONE),
        (0x4000_0000, SIGN),
        (0xC000_0000, 0),
        (0x4040_0000, SIGN | ONE),
        (0x3FFF_FFFF, 0x3448_0000),
    ];
    gives(VSIN, &cases);
    gives(VNSIN, &cases.map(|(s, expected)| (s, expected ^ SIGN)));
}

#[test]
fn a_cosine_of_a_special_number() {
    gives(
        VCOS,
        &[
            (0, ONE),
            (SIGN | DENORMAL, ONE),
            (MINUS_INFINITY, NAN),
            (0xFFC0_0000, NAN),
            (ONE, SIGN),
            (0xBF80_0000, SIGN),
            (0x4000_0000, SIGN | ONE),
            (0x4040_0000, 0),
        ],
    );
}

/// The console uses 5 bits of the exponent, so these are not correct angles.
#[test]
fn a_sine_of_a_large_number_has_the_error_of_the_console() {
    gives(
        VSIN,
        &[
            (0x514E_28B7, 0x3F7B_D484),
            // The distance is a multiple of 32.
            (0x5FEB_459A, 0),
            (0xCFFD_9E93, SIGN),
        ],
    );
}

#[test]
fn an_arcsine_of_a_special_number() {
    gives(
        VASIN,
        &[
            (0, 0),
            (SIGN | DENORMAL, SIGN),
            (ONE, ONE),
            (SIGN | ONE, SIGN | ONE),
            (0x3F7F_FFFF, 0x3F7F_FFE8),
            (0x3F80_0001, NAN),
            (0xC000_0000, NEGATIVE_NAN),
            (INFINITY, NAN),
            (0xFFC0_0000, NEGATIVE_NAN),
        ],
    );
}

/// `vrot C000, S100` with the angle 0.3.
fn rotation(size: u32, field: u32) -> [u32; 4] {
    one(VROT | size | field << 16, [0x3E99_999A, 0, 0, 0])
}

/// The results of the console test `vrot`.
const COSINE: u32 = 0x3F64_1900;
const SINE: u32 = 0x3EE8_716C;

#[test]
fn vrot_selects_the_lanes_of_the_cosine_and_the_sine() {
    assert_eq!(rotation(QUAD, 0x04), [COSINE, SINE, 0, 0]);
    assert_eq!(rotation(QUAD, 0x14), [COSINE, SINE | SIGN, 0, 0]);
    assert_eq!(rotation(QUAD, 0x0B), [0, 0, SINE, COSINE]);
}

#[test]
fn vrot_with_one_lane_for_both_writes_the_sine_to_all_others() {
    assert_eq!(rotation(QUAD, 0x00), [COSINE, SINE, SINE, SINE]);
    let negative = SINE | SIGN;
    let results = [negative, negative, negative, COSINE];
    assert_eq!(rotation(QUAD, 0x1F), results);
}

#[test]
fn vrot_of_a_short_vector_ignores_the_lanes_that_it_does_not_have() {
    assert_eq!(rotation(PAIR, 0x02), [SINE, 0, OLD, OLD]);
    assert_eq!(rotation(PAIR, 0x0A), [SINE, SINE, OLD, OLD]);
    assert_eq!(rotation(TRIPLE, 0x0C), [COSINE, 0, 0, OLD]);
}

#[test]
fn vrot_stops_if_we_do_not_know_the_result() {
    let mut vfpu = numbered_floats();
    assert!(stops(&mut vfpu, VROT | SINGLE | 4 << 8));
    // S001 is a part of C000.
    assert!(stops(&mut vfpu, VROT | QUAD | single(0, 0, 1) << 8));
    for prefix in [vpfxs(0x1_00E4), vpfxt(0x1B), vpfxd(1)] {
        run(&mut vfpu, &[prefix]);
        assert!(stops(&mut vfpu, VROT | QUAD | 4 << 8), "{prefix:#x}");
    }
}
