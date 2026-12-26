//! See docs/hardware/vfpu.md#exponents for the source of each expected value. The results of `vsbz`
//! and `vlgb`, and those of `vsbn` for normal numbers, are from our recording of a PSP-1001.

mod vfpu_program;

use psp_core::vfpu::Vfpu;
use vfpu_program::{INFINITY, NAN, ONE, PAIR, SIGN, one, stops, two};

const VSBN: u32 = 0x6100_0000;
const VSBZ: u32 = 0xD036_0000;
const VLGB: u32 = 0xD037_0000;
const VWBN: u32 = 0xD300_0000;

fn vsbn(number: u32, exponent: u32) -> u32 {
    two(VSBN, [number, 0, 0, 0], [exponent, 0, 0, 0])[0]
}

fn single(instruction: u32, number: u32) -> u32 {
    one(instruction, [number, 0, 0, 0])[0]
}

#[test]
fn vsbn_replaces_the_exponent() {
    // The low 8 bits of the integers are 0, 8, 16, 32, -127 and -128.
    for (number, exponent, expected) in [
        (0xC193_E492, 0x98A7_CA00, 0xBF93_E492),
        (0xCC0D_53CD, 0x5CEB_4D08, 0xC38D_53CD),
        (0x5300_E9C0, 0xAA9F_0310, 0x4780_E9C0),
        (0x0DA2_92B2, 0xB5B4_5F20, 0x4FA2_92B2),
        (0x7082_20E6, 0x512A_7481, 0x0002_20E6),
        (0xC02A_1DAC, 0x0A04_2081, 0x802A_1DAC),
        (0x1384_7969, 0xABBB_E180, 0x7F84_7969),
        (0xB105_EB65, 0x473B_FC80, 0xFF85_EB65),
    ] {
        assert_eq!(vsbn(number, exponent), expected, "{exponent:#x}");
    }
}

#[test]
fn vsbn_keeps_zero_and_infinity() {
    for number in [0, SIGN, INFINITY, INFINITY | SIGN] {
        assert_eq!(vsbn(number, 8), number, "{number:#x}");
    }
}

#[test]
fn vsbz_makes_a_number_from_1_to_2() {
    assert_eq!(single(VSBZ, 0x4939_650B), 0x3FB9_650B);
    assert_eq!(single(VSBZ, 0), 0);
    assert_eq!(single(VSBZ, NAN), NAN);
}

#[test]
fn vsbz_removes_the_sign_of_a_normal_number() {
    let results = [0x8080_0000, 0xBDF0_B427].map(|number| single(VSBZ, number));
    assert_eq!(results, [ONE, 0x3FF0_B427]);
}

#[test]
fn vlgb_gives_the_exponent() {
    let result = [ONE, 0x4289_C4E0, 0xBEC7_A545].map(|number| single(VLGB, number));
    assert_eq!(result, [0.0_f32, 6.0, -2.0].map(f32::to_bits));
}

#[test]
fn vlgb_of_zero_and_denormals_is_minus_infinity() {
    for number in [0, SIGN, 1, 0x007F_FFFF, 0x807F_FFFF] {
        assert_eq!(single(VLGB, number), SIGN | INFINITY, "{number:#x}");
    }
}

#[test]
fn vlgb_keeps_the_sign_of_infinity_and_nan() {
    let cases = [
        (INFINITY, INFINITY),
        (SIGN | INFINITY, SIGN | INFINITY),
        (0x7F80_0001, 0x7F81_0000),
        (0xFFC0_0000, 0xFF80_0000),
        (0x7FFF_FFFF, 0x7FFF_0000),
    ];
    for (number, result) in cases {
        assert_eq!(single(VLGB, number), result, "{number:#x}");
    }
}

#[test]
fn vwbn_sets_the_exponent_and_moves_the_fraction() {
    let vwbn = |exponent: u32, number| single(VWBN | exponent << 16, number);
    assert_eq!(vwbn(0, 0x1E3C_E508), 0x0050_8000);
    assert_eq!(vwbn(0, 0xC040_0000), 0x8040_0000);
    assert_eq!(vwbn(130, 0x4120_0000), 0x4120_0000);
    // 1.0, which moves to the right
    assert_eq!(vwbn(130, ONE), 0x4110_0000);
}

#[test]
fn vwbn_combines_the_exponent_0_with_the_new_one() {
    let vwbn = |exponent: u32, number| single(VWBN | exponent << 16, number);
    assert_eq!(vwbn(128, 0x0050_8000), 0x4050_8000);
    assert_eq!(vwbn(255, 0x8040_0000), 0xFFC0_0000);
}

#[test]
fn unknown_operands_and_sizes_stop() {
    for instruction in [VSBN, VSBZ, VLGB, VWBN] {
        let is_stop = stops(&mut Vfpu::new(), instruction | PAIR);
        assert!(is_stop, "{instruction:#x}");
    }
}
