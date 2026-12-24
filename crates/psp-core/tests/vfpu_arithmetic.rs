//! See docs/hardware/vfpu.md#arithmetic. The values are from the console results in `fcr31`,
//! `nan_gen`, `signed_zero`, `minmax_zero`, `specials`, `prefix_consume` and `prefix_sat` of
//! pspautotests, and in `vmul2` of the PPSSPP issue.

mod vfpu_program;

use vfpu_program::*;

const VADD: u32 = 0x6000_0000;
const VSUB: u32 = 0x6080_0000;
const VDIV: u32 = 0x6380_0000;
const VMUL: u32 = 0x6400_0000;
const VSCL: u32 = 0x6500_0000;
const VCRS: u32 = 0x6680_0000;
const VMIN: u32 = 0x6D00_0000;
const VMAX: u32 = 0x6D80_0000;
const VABS: u32 = 0xD001_0000;
const VNEG: u32 = 0xD002_0000;
const VSAT0: u32 = 0xD004_0000;
const VSAT1: u32 = 0xD005_0000;
const VOCP: u32 = 0xD044_0000;
const VSGN: u32 = 0xD04A_0000;

/// The operands of `prefix_consume`.
const S: [f32; 4] = [1.5, -2.5, 3.5, -4.5];
const T: [f32; 4] = [10.0, 20.0, 30.0, 40.0];
const NOT_EXACT_S: [u32; 4] = [ONE, SIGN | ONE, ONE, SIGN | ONE];
const NOT_EXACT_T: [u32; 4] = [0x33C0_0000, 0xB3C0_0000, 0x4040_0000, 0x4040_0000];
const DENORMAL_S: [u32; 4] = [0x0080_0000, 0x80FF_FFFF, 0x0040_0000, 0x8000_0001];
const DENORMAL_T: [u32; 4] = [0x3F00_0000, 0x3F00_0000, ONE, ONE];

fn consumed(opcode: u32) -> [u32; 4] {
    two_with(&CONSUMED, opcode, numbers(S), numbers(T))
}

fn consumed_one(opcode: u32) -> [u32; 4] {
    one_with(&CONSUMED, opcode, numbers(S))
}

#[test]
fn results_round_to_the_nearest_number() {
    let calculate = |opcode| two(opcode | QUAD, NOT_EXACT_S, NOT_EXACT_T);
    let sum = [0x3F80_0001, 0xBF80_0001, 0x4080_0000, 0x4000_0000];
    assert_eq!(calculate(VADD), sum);
    let difference = [0x3F7F_FFFE, 0xBF7F_FFFE, 0xC000_0000, 0xC080_0000];
    assert_eq!(calculate(VSUB), difference);
    let quotient = [0x4B2A_AAAB, 0x4B2A_AAAB, 0x3EAA_AAAB, 0xBEAA_AAAB];
    assert_eq!(calculate(VDIV), quotient);
}

#[test]
fn denormal_operands_and_results_count_as_zero() {
    let calculate = |opcode| two(opcode | QUAD, DENORMAL_S, DENORMAL_T);
    assert_eq!(calculate(VADD), DENORMAL_T);
    assert_eq!(calculate(VSUB), DENORMAL_T.map(|x| x | SIGN));
    assert_eq!(calculate(VMUL), [0, SIGN, 0, SIGN]);
    assert_eq!(calculate(VDIV), [0x0100_0000, 0x817F_FFFF, 0, SIGN]);
}

#[test]
fn a_product_becomes_zero_only_if_it_rounds_to_a_denormal() {
    let s = [0x2000_0000, 0x2000_0001, 0x2000_05A8, 0x2000_05A9];
    let t = [0x2000_0000, 0x1FFF_FFFE, 0x1FFF_F4B0, 0x1FFF_F4AE];
    let smallest = 0x0080_0000;
    assert_eq!(two(VMUL | QUAD, s, t), [smallest, smallest, smallest, 0]);
}

#[test]
fn operations_make_one_type_of_nan() {
    let (positive, negative) = (INFINITY, SIGN | INFINITY);
    let nan = [NAN; 4];
    assert_eq!(two(VADD | QUAD, [positive; 4], [negative; 4]), nan);
    assert_eq!(two(VSUB | QUAD, [positive; 4], [positive; 4]), nan);
    let signs = [NAN, SIGN | NAN, NAN, SIGN | NAN];
    let zeros = [0, SIGN, 0, SIGN];
    assert_eq!(two(VMUL | QUAD, zeros, [positive; 4]), signs);
    assert_eq!(two(VDIV | QUAD, zeros, [0; 4]), signs);
    let operands = [NAN, 0xFF81_2345, 0x7FC5_4321, 0xFFE1_2345];
    assert_eq!(two(VADD | QUAD, operands, [ONE; 4]), nan);
    assert_eq!(two(VMUL | QUAD, operands, [ONE; 4]), signs);
}

#[test]
fn a_short_vector_changes_only_its_lanes() {
    let [x, y, z, _] = numbers([2.0, 4.0, 6.0, 8.0]);
    let s = numbers([1.0, 2.0, 3.0, 4.0]);
    assert_eq!(two(VADD, s, s), [x, OLD, OLD, OLD]);
    assert_eq!(two(VADD | PAIR, s, s), [x, y, OLD, OLD]);
    assert_eq!(two(VADD | TRIPLE, s, s), [x, y, z, OLD]);
}

#[test]
fn arithmetic_uses_the_three_prefixes() {
    let all = [ONE, 0, ONE, 0];
    for opcode in [VADD, VSUB, VMUL, VMIN] {
        assert_eq!(consumed(opcode | QUAD), all, "{opcode:#x}");
    }
    assert_eq!(consumed(VMAX | QUAD), [ONE, 0x3F00_0000, ONE, 0]);
    assert_eq!(consumed(VADD | PAIR), [ONE, 0, OLD, OLD]);
}

#[test]
fn the_result_is_zero_if_a_prefix_uses_a_lane_outside_the_vector() {
    assert_eq!(consumed(VADD), [0, OLD, OLD, OLD]);
}

#[test]
fn only_the_last_lane_of_a_division_uses_the_prefixes() {
    let s = numbers(S);
    let first = [0x3E19_999A, 0xBE00_0000, 0x3DEE_EEEF];
    let with_last = |last| [first[0], first[1], first[2], last];
    assert_eq!(consumed(VDIV | QUAD), with_last(0));
    let by_itself = |prefix| two_with(&[prefix], VDIV | QUAD, s, s)[3];
    assert_eq!(by_itself(vpfxt(0xF000)), 0xFF80_0000, "0 in each lane");
    assert_eq!(by_itself(vpfxt(0xF40D)), 0xC090_0000, "1 in lane x");
    assert_eq!(by_itself(vpfxt(0x001B)), 0, "w in lane x");
    assert_eq!(by_itself(vpfxs(0x0024)), ONE, "x in lane w");
    assert_eq!(by_itself(vpfxd(0x0800)), ONE, "lane w has a mask");
}

#[test]
fn a_division_stops_if_a_result_replaces_a_later_operand() {
    const C000_WITH_ROW: u32 = 0x20;
    let mut vfpu = numbered();
    let c100 = 4 << 16;
    assert!(stops(&mut vfpu, VDIV | QUAD | c100 | C000_WITH_ROW));
    run(&mut vfpu, &[VDIV | QUAD | c100]);
}

#[test]
fn vscl_multiplies_each_lane_by_one_number() {
    let s = [ONE, SIGN | ONE, 0, SIGN];
    let t = [INFINITY, 0, 0, 0];
    let result = [INFINITY, SIGN | INFINITY, NAN, SIGN | NAN];
    assert_eq!(two(VSCL | QUAD, s, t), result);
    assert_eq!(consumed(VSCL | QUAD), [0, 0, ONE, 0]);
}

#[test]
fn vcrs_calculates_half_of_a_cross_product() {
    let (s, t) = (
        numbers([1.0, 2.0, 3.0, 0.0]),
        numbers([101.0, 102.0, 103.0, 0.0]),
    );
    let [x, y, z] = numbers([206.0, 303.0, 102.0]);
    assert_eq!(two(VCRS | TRIPLE, s, t), [x, y, z, OLD]);
    assert_eq!(consumed(VCRS | TRIPLE), [ONE, 0, 0, OLD]);
    assert!(stops(&mut numbered(), VCRS | QUAD));
}

#[test]
fn minimum_and_maximum_give_the_second_operand_if_the_two_are_equal() {
    let (s, t) = ([SIGN, 0, SIGN, 0], [0, SIGN, SIGN, 0]);
    assert_eq!(two(VMIN | QUAD, s, t), t);
    assert_eq!(two(VMAX | QUAD, s, t), t);
    let (small, large) = (0x0001_16C2, 0x0002_2D85);
    let s = [small, SIGN | small, small, SIGN | small];
    let t = [large, SIGN | large, SIGN | large, large];
    assert_eq!(two(VMIN | QUAD, s, t), t, "denormal numbers are equal");
    assert_eq!(two(VMAX | QUAD, s, t), t, "denormal numbers are equal");
}

#[test]
fn minimum_and_maximum_keep_the_bits_of_the_operands() {
    let (nan, small) = (0x7FBF_FFFF, 0x0001_16C2);
    let s = [small, SIGN | small, nan, SIGN | nan];
    let t = [nan, SIGN | nan, small, SIGN | small];
    let least = [small, SIGN | nan, small, SIGN | nan];
    let greatest = [nan, SIGN | small, nan, SIGN | small];
    assert_eq!(two(VMIN | QUAD, s, t), least);
    assert_eq!(two(VMAX | QUAD, s, t), greatest);
}

#[test]
fn vabs_and_vneg_change_only_the_sign_bit() {
    let s = [0xFF81_2345, 0x8000_0001, ONE, 0];
    assert_eq!(one(VABS | QUAD, s), s.map(|x| x & !SIGN));
    assert_eq!(one(VNEG | QUAD, s), s.map(|x| x ^ SIGN));
}

#[test]
fn vabs_and_vneg_set_bits_in_the_source_prefix() {
    assert_eq!(consumed_one(VABS | QUAD), [0; 4], "-|y| and so on");
    assert_eq!(consumed_one(VNEG | QUAD), [ONE, 0, ONE, 0], "-y, not y");
}

#[test]
fn vsat_limits_the_bits_and_keeps_nan() {
    let s = [0xFFBF_FFFF, INFINITY, SIGN, 0x8001_16C2];
    assert_eq!(one(VSAT0 | QUAD, s), [0xFFBF_FFFF, ONE, 0, 0]);
    assert_eq!(one(VSAT1 | QUAD, s), [0xFFBF_FFFF, ONE, SIGN, 0x8001_16C2]);
    assert_eq!(consumed_one(VSAT0 | QUAD), [ONE, 0, ONE, 0]);
    let from_minus_1 = [ONE, SIGN | ONE, ONE, SIGN | ONE];
    assert_eq!(consumed_one(VSAT1 | QUAD), from_minus_1);
}

#[test]
fn vsgn_gives_the_sign_as_a_number() {
    let s = [0x7FBF_FFFF, 0xFFBF_FFFF, SIGN, 0x0001_16C2];
    assert_eq!(one(VSGN | QUAD, s), [ONE, SIGN | ONE, 0, 0]);
    assert_eq!(consumed_one(VSGN | QUAD), [ONE, 0, ONE, 0]);
}

#[test]
fn vocp_subtracts_from_1() {
    let s = [0x7FBF_FFFF, ONE, SIGN | ONE, 0x8001_16C2];
    assert_eq!(one(VOCP | QUAD, s), [NAN, 0, 0x4000_0000, ONE]);
    assert_eq!(consumed_one(VOCP | QUAD), [ONE, 0, ONE, 0]);
}
