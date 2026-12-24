//! See docs/hardware/vfpu.md#comparisons for the source of each expected value.

mod vfpu_program;

use psp_core::vfpu::{Action, Vfpu};
use vfpu_program::{
    CONDITION, CONSUMED, INFINITY, NAN, OLD, ONE, PAIR, QUAD, SIGN, SINGLE, TRIPLE, column,
    get_control, numbers, one, run, set_column, set_control, stops, two, two_with, vpfxd, vpfxs,
};

const VCMP: u32 = 0x6C00_0000;
const VSCMP: u32 = 0x6E80_0000;
const VSGE: u32 = 0x6F00_0000;
const VSLT: u32 = 0x6F80_0000;
const VCMOVT: u32 = 0xD2A0_0000;
const VCMOVF: u32 = 0xD2A8_0000;
const BVF: u32 = 0x4900_0000;
const LESS: u32 = 2;
const ALWAYS: u32 = 4;

const MINUS_NAN: u32 = NAN | SIGN;
const MINUS_INFINITY: u32 = INFINITY | SIGN;
const DENORMAL: u32 = 0x0001_16C2;
const SPECIAL: [u32; 4] = [NAN, MINUS_NAN, INFINITY, MINUS_INFINITY];
const ZEROS: [u32; 4] = [0, SIGN, DENORMAL, DENORMAL | SIGN];
const MIXED: [u32; 4] = [ONE, NAN, 0, MINUS_INFINITY];

/// The condition bits after a comparison of C100 and C200, if they were `before`.
fn compared(before: u32, prefixes: &[u32], word: u32, s: [u32; 4], t: [u32; 4]) -> u32 {
    let mut vfpu = Vfpu::new();
    set_column(&mut vfpu, 1, s);
    set_column(&mut vfpu, 2, t);
    set_control(&mut vfpu, CONDITION, before);
    run(&mut vfpu, prefixes);
    run(&mut vfpu, &[VCMP | word | 8 << 16 | 4 << 8]);
    get_control(&mut vfpu, CONDITION)
}

fn all_conditions(s: [u32; 4], t: [u32; 4]) -> [u32; 16] {
    std::array::from_fn(|condition| compared(0, &[], QUAD | condition as u32, s, t))
}

#[test]
fn vcmp_has_16_conditions() {
    // FL, EQ, LT, LE, TR, NE, GE, GT, EZ, EN, EI, ES, NZ, NN, NI, NS
    let expected = [
        0x00, 0x18, 0x00, 0x18, 0x3F, 0x17, 0x1C, 0x14, 0x00, 0x13, 0x1C, 0x3F, 0x3F, 0x1C, 0x13,
        0x00,
    ];
    assert_eq!(all_conditions(SPECIAL, MIXED), expected);
    let expected = [
        0x00, 0x14, 0x11, 0x15, 0x3F, 0x1B, 0x1C, 0x18, 0x3F, 0x00, 0x00, 0x00, 0x00, 0x3F, 0x3F,
        0x3F,
    ];
    assert_eq!(all_conditions(ZEROS, MIXED), expected);
    let expected = [
        0x00, 0x11, 0x00, 0x11, 0x3F, 0x1E, 0x1D, 0x1C, 0x00, 0x00, 0x00, 0x00, 0x3F, 0x3F, 0x3F,
        0x3F,
    ];
    let normal = numbers([1.0, -1.0, 1e30, -1e-30]);
    assert_eq!(all_conditions(normal, MIXED), expected);
}

#[test]
fn vcmp_changes_only_the_bits_of_its_lanes() {
    let equal = |before, size| compared(before, &[], size | 1, [0; 4], [0; 4]);
    assert_eq!(equal(0, SINGLE), 0x31);
    assert_eq!(equal(0, PAIR), 0x33);
    assert_eq!(equal(0, TRIPLE), 0x37);
    let never = |size| compared(0x3F, &[], size, [0; 4], [0; 4]);
    assert_eq!(never(SINGLE), 0x0E);
    assert_eq!(never(PAIR), 0x0C);
    assert_eq!(never(TRIPLE), 0x08);
}

#[test]
fn vcmp_uses_the_source_prefixes() {
    let s = numbers([1.0, 2.0, 3.0, 4.0]);
    // -x in each lane, which is less than 0
    let prefix = vpfxs(0xF_0000);
    assert_eq!(compared(0, &[prefix], QUAD | LESS, s, [0; 4]), 0x3F);
    assert_eq!(compared(0, &[], QUAD | LESS, s, [0; 4]), 0);
}

#[test]
fn vcmp_stops_if_a_lane_is_outside_or_a_result_register_is_set() {
    let mut vfpu = Vfpu::new();
    run(&mut vfpu, &[vpfxs(0xE6)]);
    assert!(stops(&mut vfpu, VCMP | PAIR | LESS));
    assert!(stops(&mut vfpu, VCMP | QUAD | 1 << 4));
}

#[test]
fn vscmp_gives_the_sign_of_the_difference() {
    let s = numbers([1.0, 2.0, -3.0, 0.0]);
    let t = [0x4000_0000, ONE, 0xC040_0000, SIGN];
    let result = two(VSCMP | QUAD, s, t);
    assert_eq!(result, numbers([-1.0, 1.0, 0.0, 0.0]));
}

#[test]
fn vsge_and_vslt_give_1_or_0() {
    let s = numbers([1.0, 2.0, 2.0, -1.0]);
    let t = numbers([2.0, 1.0, 2.0, 1.0]);
    assert_eq!(two(VSGE | QUAD, s, t), numbers([0.0, 1.0, 1.0, 0.0]));
    assert_eq!(two(VSLT | QUAD, s, t), numbers([1.0, 0.0, 0.0, 1.0]));
    assert_eq!(two(VSGE | QUAD, [NAN; 4], t), [0; 4]);
    assert_eq!(two(VSLT | QUAD, [NAN; 4], t), [0; 4]);
}

#[test]
fn vsge_and_vslt_use_the_prefixes() {
    let s = numbers([1.5, -2.5, 3.5, -4.5]);
    let t = numbers([10.0, 20.0, 30.0, 40.0]);
    let result = two_with(&CONSUMED, VSGE | QUAD, s, t);
    assert_eq!(result, numbers([1.0, 0.0, 1.0, 0.0]));
    let result = two_with(&CONSUMED, VSLT | QUAD, s, t);
    assert_eq!(result, numbers([0.0, 1.0, 0.0, 1.0]));
}

/// The result of `opcode C000, C100, selector` with these condition bits.
fn moved(condition: u32, opcode: u32, selector: u32) -> [u32; 4] {
    let mut vfpu = Vfpu::new();
    set_column(&mut vfpu, 0, [OLD; 4]);
    set_column(&mut vfpu, 1, [1, 2, 3, 4]);
    set_control(&mut vfpu, CONDITION, condition);
    run(&mut vfpu, &[opcode | selector << 16 | 4 << 8]);
    column(&mut vfpu, 0)
}

#[test]
fn vcmov_uses_one_condition_for_all_lanes() {
    for selector in 0..6 {
        let bit = 1 << selector;
        assert_eq!(moved(bit, VCMOVT | QUAD, selector), [1, 2, 3, 4]);
        assert_eq!(moved(!bit & 0x3F, VCMOVT | QUAD, selector), [OLD; 4]);
        assert_eq!(moved(bit, VCMOVF | QUAD, selector), [OLD; 4]);
        assert_eq!(moved(!bit & 0x3F, VCMOVF | QUAD, selector), [1, 2, 3, 4]);
    }
}

#[test]
fn vcmov_with_6_uses_the_condition_of_each_lane() {
    assert_eq!(moved(0b0101, VCMOVT | QUAD, 6), [1, OLD, 3, OLD]);
    assert_eq!(moved(0b0101, VCMOVF | QUAD, 6), [OLD, 2, OLD, 4]);
    assert_eq!(moved(0b0101, VCMOVT | PAIR, 6), [1, OLD, OLD, OLD]);
}

#[test]
fn vcmov_with_7_uses_a_condition_that_is_0() {
    assert_eq!(moved(0x3F, VCMOVT | QUAD, 7), [OLD; 4]);
    assert_eq!(moved(0x3F, VCMOVF | QUAD, 7), [1, 2, 3, 4]);
}

#[test]
fn vcmov_ignores_bit_20() {
    assert_eq!(moved(1, VCMOVT | QUAD | 1 << 20, 0), [1, 2, 3, 4]);
    assert_eq!(moved(0, VCMOVT | QUAD | 1 << 20, 0), [OLD; 4]);
}

#[test]
fn vcmov_uses_only_the_prefix_s() {
    // C100[-x, -y, -z, -w], and all condition bits are 1 after a reset
    let mut vfpu = Vfpu::new();
    set_column(&mut vfpu, 1, numbers([1.0, 2.0, 3.0, 4.0]));
    run(&mut vfpu, &[vpfxs(0xF_00E4), VCMOVT | QUAD | 4 << 8]);
    assert_eq!(column(&mut vfpu, 0), numbers([-1.0, -2.0, -3.0, -4.0]));
    run(&mut vfpu, &[vpfxd(0x55)]);
    assert!(stops(&mut vfpu, VCMOVT | QUAD | 4 << 8));
}

/// The branches with these condition bits: `bvf`, `bvt`, `bvfl` and `bvtl`.
fn branches(condition: u32, selector: u32) -> [bool; 4] {
    let mut vfpu = Vfpu::new();
    set_control(&mut vfpu, CONDITION, condition);
    std::array::from_fn(|branch_type| {
        let instruction = BVF | selector << 18 | (branch_type as u32) << 16;
        let likely = branch_type >= 2;
        match vfpu.execute(instruction, 0) {
            Ok(Action::Branch { taken, likely: l }) if l == likely => taken,
            other => panic!("{instruction:#010x} gave {other:?}"),
        }
    })
}

#[test]
fn the_branches_use_one_condition_bit() {
    for selector in 0..6 {
        let is_set = branches(1 << selector, selector);
        assert_eq!(is_set, [false, true, false, true], "{selector}");
        let is_clear = branches(!(1 << selector) & 0x3F, selector);
        assert_eq!(is_clear, [true, false, true, false], "{selector}");
    }
    for selector in [6, 7] {
        let result = branches(0x3F, selector);
        assert_eq!(result, [true, false, true, false], "{selector}");
    }
}

#[test]
fn a_branch_does_not_use_the_prefixes() {
    let mut vfpu = Vfpu::new();
    run(&mut vfpu, &[vpfxs(0xE5)]);
    assert!(vfpu.execute(BVF, 0).is_ok());
    assert_eq!(get_control(&mut vfpu, 0), 0xE5);
}

#[test]
fn a_comparison_and_a_move_make_a_limit() {
    // The smaller one of C100 and 2
    let s = numbers([1.0, 2.0, 3.0, 4.0]);
    let mut vfpu = Vfpu::new();
    set_column(&mut vfpu, 0, numbers([2.0; 4]));
    set_column(&mut vfpu, 1, s);
    run(&mut vfpu, &[VCMP | QUAD | LESS | 4 << 8]);
    run(&mut vfpu, &[VCMOVT | QUAD | 6 << 16 | 4 << 8]);
    assert_eq!(column(&mut vfpu, 0), numbers([1.0, 2.0, 2.0, 2.0]));
    assert_eq!(one(VCMOVT | QUAD | ALWAYS << 16, s), s);
}
