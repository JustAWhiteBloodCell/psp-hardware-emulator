//! See docs/hardware/vfpu.md#prefixes. The values are from the console results in
//! `prefixes`, `prefix_consume` and `prefix_load` of pspautotests.

mod vfpu_program;

use vfpu_program::*;

const HALF: u32 = 0x3F00_0000;
const ONE: u32 = 0x3F80_0000;
const TWO: u32 = 0x4000_0000;
const THREE: u32 = 0x4040_0000;
const SIGN: u32 = 0x8000_0000;

const NAN: u32 = 0xFFBF_FFFF;
const INFINITY: u32 = 0x7F80_0000;
const SPECIAL: [u32; 4] = [NAN, SIGN | INFINITY, SIGN, THREE];

const NO_EFFECT: u32 = 0xE4;

/// Sets the three prefixes, and runs `vmov.q C000, C100`.
fn moved(values: [u32; 4], s: u32, d: u32) -> [u32; 4] {
    let mut vfpu = numbered();
    set_column(&mut vfpu, 1, values);
    run(&mut vfpu, &[vpfxs(s), vpfxd(d), vmov(QUAD, 0, 4)]);
    column(&mut vfpu, 0)
}

#[test]
fn a_source_prefix_changes_the_sequence() {
    let values = [1, 2, 3, 4];
    assert_eq!(moved(values, NO_EFFECT, 0), [1, 2, 3, 4]);
    assert_eq!(moved(values, 0x1B, 0), [4, 3, 2, 1]);
    assert_eq!(moved(values, 0x00, 0), [1, 1, 1, 1]);
}

#[test]
fn a_source_prefix_changes_the_sign_bit() {
    let [nan, infinity, zero, three] = SPECIAL;
    let negative = moved(SPECIAL, 0xF_00E4, 0);
    assert_eq!(
        negative,
        [nan ^ SIGN, infinity ^ SIGN, zero ^ SIGN, three ^ SIGN]
    );
    let absolute = [nan & !SIGN, INFINITY, 0, THREE];
    assert_eq!(moved(SPECIAL, 0x0FE4, 0), absolute);
    assert_eq!(moved(SPECIAL, 0xF_0FE4, 0), absolute.map(|x| x | SIGN));
}

#[test]
fn a_source_prefix_gives_constants() {
    // The sequences are 0, 1, 2, 3 and 1/2, 1/3, 1/4, 1/6 and -1, -2, -3, -1/2.
    assert_eq!(moved(SPECIAL, 0xF824, 0), [0, ONE, TWO, THREE]);
    let fractions = [HALF, 0x3EAA_AAAB, 0x3E80_0000, 0x3E2A_AAAB];
    assert_eq!(moved(SPECIAL, 0xFEE7, 0), fractions);
    let negative = [ONE, TWO, THREE, HALF].map(|x| x | SIGN);
    assert_eq!(moved(SPECIAL, 0xF_F4C9, 0), negative);
}

#[test]
fn a_destination_prefix_limits_the_values() {
    let from_0 = moved(SPECIAL, NO_EFFECT, 0x55);
    assert_eq!(from_0, [NAN, 0, 0, ONE]);
    let from_minus_1 = moved(SPECIAL, NO_EFFECT, 0xFF);
    assert_eq!(from_minus_1, [NAN, SIGN | ONE, SIGN, ONE]);
    assert_eq!(moved([HALF; 4], NO_EFFECT, 0x77), [HALF; 4]);
}

#[test]
fn a_limit_type_of_2_has_no_effect() {
    assert_eq!(moved(SPECIAL, NO_EFFECT, 0xAA), SPECIAL);
}

#[test]
fn a_destination_prefix_can_keep_the_old_value() {
    // vpfxd 0:1, m, -1:1, m
    let result = moved([THREE; 4], NO_EFFECT, 0xA31);
    assert_eq!(result, [ONE, 1001, ONE, 1003]);
}

#[test]
fn the_next_instruction_uses_the_prefixes_one_time() {
    let mut vfpu = numbered();
    let prefixes = [vpfxs(0x00), vpfxt(0xF40D), vpfxd(0xE00)];
    run(&mut vfpu, &prefixes);
    run(&mut vfpu, &[vmov(QUAD, 0, 4)]);
    assert_eq!(column(&mut vfpu, 0), [1100, 1001, 1002, 1003]);
    assert_eq!(get_control(&mut vfpu, PREFIX_S), NO_EFFECT);
    assert_eq!(get_control(&mut vfpu, PREFIX_T), NO_EFFECT);
    assert_eq!(get_control(&mut vfpu, PREFIX_D), 0);
    run(&mut vfpu, &[vmov(QUAD, 0, 4)]);
    assert_eq!(column(&mut vfpu, 0), [1100, 1101, 1102, 1103]);
}

#[test]
fn moves_and_waits_do_not_use_the_prefixes() {
    let mut vfpu = numbered();
    run(&mut vfpu, &[vpfxs(0x1B), vpfxd(0xA31)]);
    // vnop, vsync and vflush
    run(&mut vfpu, &[0xFFFF_0000, 0xFFFF_0320, 0xFFFF_040D]);
    set(&mut vfpu, 0, THREE);
    assert_eq!(get(&mut vfpu, 0), THREE);
    assert_eq!(get_control(&mut vfpu, PREFIX_S), 0x1B);
    assert_eq!(get_control(&mut vfpu, PREFIX_D), 0xA31);
}

#[test]
fn a_move_of_a_small_matrix_with_a_prefix_stops() {
    let mut vfpu = numbered();
    run(&mut vfpu, &[vpfxs(0x4E)]);
    assert!(stops(&mut vfpu, vmmov(TRIPLE, 0, 4)));
}

#[test]
fn vmov_reads_0_from_a_lane_outside_the_vector() {
    let mut vfpu = numbered();
    // vpfxs z, w, z, w
    run(&mut vfpu, &[vpfxs(0xEE), vmov(PAIR, 0, 4)]);
    assert_eq!(column(&mut vfpu, 0), [0, 0, 1002, 1003]);
}

#[test]
fn a_short_vector_ignores_the_prefix_of_the_other_lanes() {
    let mut vfpu = numbered();
    // vpfxs y, x, x, x
    run(&mut vfpu, &[vpfxs(0x01), vmov(PAIR, 0, 4)]);
    assert_eq!(column(&mut vfpu, 0), [1101, 1100, 1002, 1003]);
}
