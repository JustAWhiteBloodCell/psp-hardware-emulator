//! See docs/hardware/vfpu.md#conversions for the source of each expected value.

mod vfpu_program;

use psp_core::vfpu::Vfpu;
use vfpu_program::{
    CONSUMED, INFINITY, NAN, OLD, PAIR, QUAD, SIGN, SINGLE, TRIPLE, numbers, one, one_with, run,
    stops, vpfxd, vpfxs,
};

const VF2IN: u32 = 0xD200_0000;
const VF2IZ: u32 = 0xD220_0000;
const VF2IU: u32 = 0xD240_0000;
const VF2ID: u32 = 0xD260_0000;
const VI2F: u32 = 0xD280_0000;
const VF2H: u32 = 0xD032_0000;
const VH2F: u32 = 0xD033_0000;
const VUC2IFS: u32 = 0xD038_0000;
const VC2I: u32 = 0xD039_0000;
const VUS2I: u32 = 0xD03A_0000;
const VS2I: u32 = 0xD03B_0000;
const VI2UC: u32 = 0xD03C_0000;
const VI2C: u32 = 0xD03D_0000;
const VI2US: u32 = 0xD03E_0000;
const VI2S: u32 = 0xD03F_0000;
const VT4444: u32 = 0xD059_0000;
const VT5551: u32 = 0xD05A_0000;
const VT5650: u32 = 0xD05B_0000;

const LARGEST: u32 = 0x7FFF_FFFF;
const SMALLEST: u32 = 0x8000_0000;

fn scale(exponent: u32) -> u32 {
    exponent << 16
}

#[test]
fn vf2i_rounds_in_four_directions() {
    let halves = numbers([0.5, 1.5, -0.5, 2.5]);
    for (opcode, expected) in [
        (VF2IN, [0, 2, 0, 2]),
        (VF2IZ, [0, 1, 0, 2]),
        (VF2IU, [1, 2, 0, 3]),
        (VF2ID, [0, 1, u32::MAX, 2]),
    ] {
        assert_eq!(one(opcode | QUAD, halves), expected, "{opcode:#x}");
    }
}

#[test]
fn vf2i_multiplies_by_a_power_of_2_before_it_rounds() {
    let values = numbers([0.3, -0.3, 0.7, -0.7]);
    for (opcode, expected) in [
        (VF2IN, [0xA, 0xFFFF_FFF6, 0x16, 0xFFFF_FFEA]),
        (VF2IZ, [0x9, 0xFFFF_FFF7, 0x16, 0xFFFF_FFEA]),
        (VF2IU, [0xA, 0xFFFF_FFF7, 0x17, 0xFFFF_FFEA]),
        (VF2ID, [0x9, 0xFFFF_FFF6, 0x16, 0xFFFF_FFE9]),
    ] {
        let result = one(opcode | QUAD | scale(5), values);
        assert_eq!(result, expected, "{opcode:#x}");
    }
    let result = one(VF2IU | QUAD | scale(31), values);
    assert_eq!(result, [0x2666_6680, 0xD999_9980, 0x5999_9980, 0xA666_6680]);
}

#[test]
fn vf2i_limits_the_result() {
    let limits = [LARGEST, LARGEST, LARGEST, SMALLEST];
    let special = [NAN, NAN | SIGN, INFINITY, INFINITY | SIGN];
    assert_eq!(one(VF2IN | QUAD, special), limits);
    let large = numbers([3e9, -3e9, 1e30, -1e30]);
    let limits = [LARGEST, SMALLEST, LARGEST, SMALLEST];
    assert_eq!(one(VF2IZ | QUAD, large), limits);
}

#[test]
fn vf2i_uses_0_for_a_denormal() {
    let small = [0x0080_0000, 0x80FF_FFFF, 0x0040_0000, 0x8000_0001];
    assert_eq!(one(VF2IU | QUAD, small), [1, 0, 0, 0]);
    assert_eq!(one(VF2ID | QUAD, small), [0, u32::MAX, 0, 0]);
}

#[test]
fn vi2f_divides_by_a_power_of_2() {
    let integers = [0, 1, u32::MAX, 0x1234_5678];
    let result = one(VI2F | QUAD | scale(31), integers);
    assert_eq!(result, [0, 0x3000_0000, 0xB000_0000, 0x3E11_A2B4]);
    assert_eq!(
        one(VI2F | PAIR, [3, SMALLEST, 0, 0])[..2],
        [0x4040_0000, 0xCF00_0000]
    );
}

#[test]
fn vi2f_rounds_to_the_nearest_number() {
    let integers = [
        16_777_217,
        16_777_217_u32.wrapping_neg(),
        LARGEST,
        16_777_219,
    ];
    let expected = [0x4B80_0000, 0xCB80_0000, 0x4F00_0000, 0x4B80_0002];
    assert_eq!(one(VI2F | QUAD, integers), expected);
}

#[test]
fn vf2h_ignores_the_bits_that_it_loses() {
    let halfway = [0x3F80_2000, 0x3F80_1000, 0x3F80_3000, 0xBF80_1000];
    assert_eq!(
        one(VF2H | QUAD, halfway),
        [0x3C00_3C01, 0xBC00_3C01, OLD, OLD]
    );
    let largest = [0x477F_E000, 0x477F_F000, 0x4780_0000, 0x7149_F2CA];
    assert_eq!(
        one(VF2H | QUAD, largest),
        [0x7BFF_7BFF, 0x7C00_7C00, OLD, OLD]
    );
    let smallest = [0x807F_FFFF, 0x387F_FFFF, 0xB87F_FFFF, 0x3880_0001];
    assert_eq!(
        one(VF2H | QUAD, smallest),
        [0x0000_8000, 0x0400_8000, OLD, OLD]
    );
}

#[test]
fn vf2h_keeps_the_low_bits_of_a_nan() {
    let special = [0x7F80_0001, 0x7FC0_0000, 0x7F80_2000, 0xFFBF_F001];
    assert_eq!(
        one(VF2H | QUAD, special),
        [0x7C00_7C01, 0xFC01_7C00, OLD, OLD]
    );
    let pair = [0x7FBF_FFFF, INFINITY | SIGN, 0, 0];
    assert_eq!(one(VF2H | PAIR, pair), [0xFC00_7FFF, OLD, OLD, OLD]);
}

#[test]
fn vh2f_reads_the_low_half_first() {
    let halves = [0x7BFF_3C00, 0xFC01_83FF, 0, 0];
    let expected = [0x3F80_0000, 0x477F_E000, 0x8000_0000, 0xFF80_0001];
    assert_eq!(one(VH2F | PAIR, halves), expected);
    let result = one(VH2F | SINGLE, halves);
    assert_eq!(result, [0x3F80_0000, 0x477F_E000, OLD, OLD]);
}

#[test]
fn integers_with_8_bits_become_integers_with_32_bits() {
    let bytes = [0xFF7F_8001, 0, 0, 0];
    let result = one(VC2I, bytes);
    assert_eq!(result, [0x0100_0000, 0x8000_0000, 0x7F00_0000, 0xFF00_0000]);
    let result = one(VUC2IFS, bytes);
    assert_eq!(result, [0x0080_8080, 0x4040_4040, 0x3FBF_BFBF, 0x7FFF_FFFF]);
    for opcode in [VC2I, VUC2IFS] {
        assert_eq!(one(opcode | QUAD, bytes), one(opcode, bytes));
    }
}

#[test]
fn integers_with_16_bits_become_integers_with_32_bits() {
    let halves = [0x0123_4567, 0x89AB_CDEF, 0, 0];
    let result = one(VS2I | PAIR, halves);
    assert_eq!(result, [0x4567_0000, 0x0123_0000, 0xCDEF_0000, 0x89AB_0000]);
    let result = one(VUS2I | PAIR, halves);
    assert_eq!(result, [0x22B3_8000, 0x0091_8000, 0x66F7_8000, 0x44D5_8000]);
    assert_eq!(one(VS2I, halves), [0x4567_0000, 0x0123_0000, OLD, OLD]);
}

#[test]
fn integers_with_32_bits_become_shorter_integers() {
    let integers = [0x1234_5678, 0xFEDC_BA98, 0x7FFF_FFFF, 0x0080_0000];
    assert_eq!(one(VI2C | QUAD, integers), [0x007F_FE12, OLD, OLD, OLD]);
    assert_eq!(one(VI2UC | QUAD, integers), [0x01FF_0024, OLD, OLD, OLD]);
    let result = one(VI2S | QUAD, integers);
    assert_eq!(result, [0xFEDC_1234, 0x0080_7FFF, OLD, OLD]);
    let result = one(VI2US | QUAD, integers);
    assert_eq!(result, [0x0000_2468, 0x0100_FFFF, OLD, OLD]);
    assert_eq!(one(VI2S | PAIR, integers), [0xFEDC_1234, OLD, OLD, OLD]);
}

#[test]
fn colors_lose_their_low_bits() {
    let colors = [0x3F80_0000, 0x4000_0000, 0xFFFF_FFFF, 0x1122_3344];
    let result = one(VT4444 | QUAD, colors);
    assert_eq!(result, [0x4000_3800, 0x1234_FFFF, OLD, OLD]);
    let result = one(VT5551 | QUAD, colors);
    assert_eq!(result, [0x0000_4000, 0x10C8_FFFF, OLD, OLD]);
    let result = one(VT5650 | QUAD, colors);
    assert_eq!(result, [0x0000_8000, 0x2188_FFFF, OLD, OLD]);
}

#[test]
fn the_prefixes_change_the_bits_of_the_operand_and_the_result() {
    let floats = numbers([1.5, -2.5, 3.5, -4.5]);
    let result = one_with(&CONSUMED, VI2UC | QUAD, floats);
    assert_eq!(result, [0x0081_0080, OLD, OLD, OLD]);
    let result = one_with(&CONSUMED, VI2US | QUAD, floats);
    assert_eq!(result, [0x0000_8040, 0x0000_8120, OLD, OLD]);
}

#[test]
fn the_destination_prefix_of_an_unpack_has_a_lane_for_each_result() {
    let bytes = [0x3FC0_0000, 0, 0, 0];
    let negative = vpfxs(0x1_00E4);
    let result = one_with(&[negative], VUC2IFS, bytes);
    assert_eq!(result, [0, 0, 0x6060_6060, 0x5FDF_DFDF]);
    let result = one_with(&[vpfxd(0x55)], VUC2IFS, bytes);
    assert_eq!(result, [0, 0, 0x3F80_0000, 0x1F9F_9F9F]);
    let result = one_with(&[vpfxd(0x500)], VUC2IFS, bytes);
    assert_eq!(result, [OLD, 0, OLD, 0x1F9F_9F9F]);
}

#[test]
fn a_conversion_of_integers_stops_if_a_lane_is_outside() {
    let mut vfpu = Vfpu::new();
    // vpfxs y
    run(&mut vfpu, &[vpfxs(0xE5)]);
    assert!(stops(&mut vfpu, VUC2IFS | 4 << 8));
}

#[test]
fn sizes_that_the_assembler_refuses_stop() {
    let refused = [
        VI2C | PAIR,
        VI2UC | TRIPLE,
        VI2S | TRIPLE,
        VI2US | SINGLE,
        VC2I | PAIR,
        VUC2IFS | TRIPLE,
        VS2I | TRIPLE,
        VUS2I | QUAD,
        VF2H | SINGLE,
        VF2H | TRIPLE,
        VH2F | TRIPLE,
        VH2F | QUAD,
        VT4444 | PAIR,
        VT5551 | TRIPLE,
        VT5650 | SINGLE,
    ];
    for instruction in refused {
        assert!(stops(&mut Vfpu::new(), instruction), "{instruction:#x}");
    }
}
