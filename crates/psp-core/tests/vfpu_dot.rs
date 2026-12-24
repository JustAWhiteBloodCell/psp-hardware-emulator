//! See docs/hardware/vfpu.md#dot-product. The exact values are from the console recordings in the
//! PPSSPP issue. The others are from `nan_gen`, `signed_zero`, `fcr31`, `prefix_lanes`,
//! `prefix_consume` and `undefined` of pspautotests.

mod vfpu_program;

use vfpu_program::*;

const VDOT: u32 = 0x6480_0000;
const VHDP: u32 = 0x6600_0000;
const VDET: u32 = 0x6700_0000;
const VFAD: u32 = 0xD046_0000;
const VAVG: u32 = 0xD047_0000;

fn dot(s: [u32; 4], t: [u32; 4]) -> u32 {
    let [result, others @ ..] = two(VDOT | QUAD, s, t);
    assert_eq!(others, [OLD; 3]);
    result
}

#[test]
fn a_dot_product_of_normal_numbers_agrees_with_a_console() {
    let s = [0x3FBA_EFF0, 0x3FF4_85FD, 0x3FBE_CA29, 0x3FC8_ED30];
    let t = [0x3FB7_656B, 0x3F87_9519, 0x3FC7_18AF, 0x3FAC_20CF];
    assert_eq!(dot(s, t), 0x4108_B9D3);
    let s = [0x3FAE_F5B8, 0x3FBF_29D0, 0x3FD5_12F3, 0xBF83_24AF];
    let t = [0x3FC7_DAF3, 0xBFEE_EDB5, 0x3FF5_AB7C, 0xBFF7_947B];
    assert_eq!(dot(s, t), 0x4090_BD4C);
    let s = [0x40A4_0FD2, 0xBDED_D084, 0xC065_F659, 0xBFA7_2EBB];
    let t = [0x431E_42FE, 0xC348_17E0, 0xC0DB_E0E8, 0x3FD0_6C50];
    assert_eq!(dot(s, t), 0x4456_4C6E);
}

#[test]
fn a_dot_product_loses_the_low_bits_of_its_terms() {
    let s = [0x3F7C_0840, 0x3F7D_9B52, 0, 0];
    let t = [0x3F80_B7C9, 0xBF7C_C525, 0, 0];
    assert_eq!(dot(s, t), 0x3C42_7B80);
    let s = [0x3F80_0014, 0x3F80_000C, 0, 0];
    let t = [0x3F7F_FFCD, 0xBF80_002B, 0, 0];
    assert_eq!(dot(s, t), 0xB6F4_0000);
    let small_terms = [0x33C0_0000, 0xB3C0_0000, 0x4040_0000, 0x4040_0000];
    let signs = [ONE, SIGN | ONE, ONE, SIGN | ONE];
    assert_eq!(dot(signs, small_terms), 0);
}

#[test]
fn a_small_negative_sum_becomes_negative_zero() {
    let t = |small: u32| [ONE, 0xB33B_4F2C - small, SIGN | ONE, 0xB361_F657 - small];
    assert_eq!(dot([ONE; 4], t(0)), SIGN);
    let half = 0x0080_0000;
    assert_eq!(dot([ONE; 4], t(half)), 0);
}

#[test]
fn a_dot_product_can_round_up_to_the_next_power_of_2() {
    let s = [0xBF65_1192, 0x3EE4_94A2, 0x3B8E_0839, 0xBDD6_F418];
    let t = [0xBF65_119F, 0x3EE4_94AE, 0x3B8E_0840, 0];
    assert_eq!(dot(s, t), ONE);
}

#[test]
fn a_denormal_operand_of_a_dot_product_is_zero() {
    let s = [0xB12C_0E2C, 0x74FA_9C94, 0x1CA5_4258, 0x2EFE_D155];
    let t = [0x0F70_27B8, 0x8034_B405, 0xB678_3494, 0x1310_0FDA];
    assert_eq!(dot(s, t), 0x93A0_3A36);
}

#[test]
fn a_dot_product_gives_infinity_nan_and_zero() {
    let negative = SIGN | INFINITY;
    assert_eq!(dot([INFINITY, 0, 0, 0], [0; 4]), NAN);
    assert_eq!(dot([INFINITY, negative, 0, 0], [ONE; 4]), NAN);
    assert_eq!(dot([negative, ONE, 0, 0], [ONE; 4]), negative);
    assert_eq!(dot([0xFF81_2345, 0, 0, 0], [ONE; 4]), NAN);
    assert_eq!(dot([ONE; 4], [SIGN; 4]), 0, "each term is -0");
    let s = [0x2360_D4E4, 0x620B_0017, 0x753A_C3F9, 0x58AB_3557];
    let t = [0x9CB5_666D, 0xB2F5_BD5A, 0x616E_768C, 0x4CDF_5702];
    assert_eq!(dot(s, t), INFINITY, "the sum is too large");
}

/// The operands of `prefix_lanes`.
const S: [f32; 4] = [1.0, 2.0, 3.0, 9.0];
const T: [f32; 4] = [1.0, 1.0, 1.0, 5.0];

fn assert_sum(prefixes: &[u32], opcode: u32, expected: f32) {
    let result = two_with(prefixes, opcode, numbers(S), numbers(T))[0];
    assert_eq!(result, expected.to_bits(), "{opcode:#x} must be {expected}");
}

const T_XYZ_HALF: u32 = 0xDD00_80E4;

#[test]
fn constants_outside_the_vector_are_a_part_of_the_sum() {
    assert_sum(&[], VDOT | TRIPLE, 6.0);
    let two_constants = [vpfxs(0x8824), T_XYZ_HALF];
    assert_sum(&two_constants, VDOT | TRIPLE, 7.5);
    assert_sum(&two_constants[..1], VDOT | TRIPLE, 6.0);
    assert_sum(&two_constants, VHDP | TRIPLE, 5.5);
    let sum = |opcode| one_with(&two_constants[..1], opcode | TRIPLE, numbers(S))[0];
    assert_eq!([VFAD, VAVG].map(sum), numbers([9.0, 3.0]));
    let pair = [vpfxs(0xC4C4), vpfxt(0xC064)];
    assert_sum(&pair, VDOT | PAIR, 9.5);
    assert_sum(&pair, VDET | PAIR, 5.5);
}

#[test]
fn a_lane_after_the_vector_cannot_use_its_registers() {
    let mut vfpu = numbered();
    run(&mut vfpu, &[vpfxs(0x24), vpfxt(0x24)]);
    assert!(stops(&mut vfpu, VDOT | TRIPLE | 8 << 16 | 4 << 8));
}

#[test]
fn vhdp_uses_1_as_the_last_lane() {
    assert_sum(&[], VHDP | TRIPLE, 4.0);
    assert_sum(&[], VHDP | PAIR, 2.0);
    assert_sum(&[], VHDP | QUAD, 11.0);
}

#[test]
fn vfad_and_vavg_add_the_lanes() {
    let s = numbers([1.0, 2.0, 3.0, 4.0]);
    let results = |opcode| [PAIR, TRIPLE, QUAD].map(|size| one(opcode | size, s)[0]);
    assert_eq!(results(VFAD), numbers([3.0, 6.0, 10.0]));
    assert_eq!(results(VAVG), numbers([1.5, 2.0, 2.5]));
    assert_eq!(one(VFAD | QUAD, [SIGN; 4])[0], 0);
}

#[test]
fn vdet_accepts_all_sizes() {
    let result = |size| {
        let mut vfpu = numbered_floats();
        run(&mut vfpu, &[VDET | size | 8 << 16 | 4 << 8]);
        get(&mut vfpu, 0)
    };
    let all = [SINGLE, PAIR, TRIPLE, QUAD].map(result);
    assert_eq!(all, [0, 0xC2C8_0000, 0x49A1_AEC0, 0x4A21_D454]);
}

#[test]
fn the_sum_instructions_use_the_prefixes() {
    let (s, t) = (
        numbers([1.5, -2.5, 3.5, -4.5]),
        numbers([10.0, 20.0, 30.0, 40.0]),
    );
    let limited = |opcode| two_with(&CONSUMED, opcode | QUAD, s, t)[0];
    assert_eq!([VDOT, VHDP].map(limited), [ONE, ONE]);
    let limited = |opcode| one_with(&CONSUMED, opcode | QUAD, s)[0];
    assert_eq!([VFAD, VAVG].map(limited), [0, 0x3F00_0000]);
}
