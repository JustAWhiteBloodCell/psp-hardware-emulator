//! See docs/hardware/vfpu.md#random-numbers for the source of each expected value.

mod vfpu_program;

use psp_core::vfpu::Vfpu;
use vfpu_program::{
    OLD, PAIR, QUAD, RANDOM, SINGLE, TRIPLE, column, get, get_control, run, set, set_column,
    set_control, single, stops, vpfxd, vpfxs,
};

const VRNDS: u32 = 0xD020_0000;
const VRNDI: u32 = 0xD021_0000;
const VRNDF1: u32 = 0xD022_0000;
const VRNDF2: u32 = 0xD023_0000;

fn with_seed(seed: u32) -> Vfpu {
    let mut vfpu = Vfpu::new();
    set(&mut vfpu, single(1, 0, 0), seed);
    // vrnds.s S100
    run(&mut vfpu, &[VRNDS | 4 << 8]);
    vfpu
}

/// The 20 bits of each register that a program can change.
fn state(vfpu: &mut Vfpu) -> [u32; 8] {
    std::array::from_fn(|index| get_control(vfpu, RANDOM + index as u32) ^ 0x3F80_0000)
}

fn next(vfpu: &mut Vfpu) -> u32 {
    run(vfpu, &[VRNDI]);
    get(vfpu, 0)
}

fn draw(vfpu: &mut Vfpu, instruction: u32) -> [u32; 4] {
    set_column(vfpu, 0, [OLD; 4]);
    run(vfpu, &[instruction]);
    column(vfpu, 0)
}

#[test]
fn vrnds_puts_the_seed_in_all_parts_of_the_state() {
    let result = state(&mut with_seed(0x1234_5678));
    let expected = [
        0x8_5678, 0x7_5678, 0x6_5678, 0x5_5678, 0x4_1234, 0x3_1234, 0x2_1234, 0x1_1234,
    ];
    assert_eq!(result, expected);
}

#[test]
fn vrndi_gives_the_sequence_of_the_console() {
    for (seed, expected) in [
        (0, [0x1, 0x1_0DCE, 0x1C59_83F7, 0xC359_37CC]),
        (1, [0x5_2DF3, 0x2061_8A01, 0x6125_E0A7, 0x4068_A3E1]),
        (
            0x1234_5678,
            [0x632F_0A9E, 0x9CB0_65E1, 0xA483_C0E3, 0x752E_3534],
        ),
        (u32::MAX, [0x2_D24F, 0xDFB0_959D, 0xEA15_6854, 0x4A6B_EDED]),
        (
            0x8000_0000,
            [0x8_4001, 0x8909_9253, 0x46EA_C541, 0x9911_3A65],
        ),
        (
            0xDEAD_BEEF,
            [0xA4F7_24D7, 0xE838_13C0, 0xE6F6_0AB9, 0x73F2_42ED],
        ),
    ] {
        let mut vfpu = with_seed(seed);
        let result = [(); 4].map(|()| next(&mut vfpu));
        assert_eq!(result, expected, "{seed:#x}");
    }
}

#[test]
fn vrndi_changes_the_state() {
    let mut vfpu = with_seed(u32::MAX);
    next(&mut vfpu);
    let expected = [
        0x2_F234, 0x0_E01F, 0xFFFF, 0xFFFC, 0xFFFE, 0x3, 0xFFFF, 0xFFFF,
    ];
    assert_eq!(state(&mut vfpu), expected);
}

#[test]
fn a_program_can_write_the_state() {
    let mut vfpu = Vfpu::new();
    let written = [
        0x1234_5678,
        0x9ABC_DEF0,
        0x0F0F_0F0F,
        0xF0F0_F0F0,
        0x00FF_00FF,
        0xFF00_FF00,
        0x55AA_55AA,
        0xAA55_AA55,
    ];
    for (index, value) in (RANDOM..).zip(written) {
        set_control(&mut vfpu, index, value);
    }
    let result = [(); 4].map(|()| next(&mut vfpu));
    assert_eq!(result, [0x9DC4_964B, 0x6B9F_DC0A, 0x6DB3_4FE8, 0x4ABD_5CCE]);
}

#[test]
fn vrndf1_and_vrndf2_use_the_low_bits_as_the_fraction() {
    let mut vfpu = with_seed(1);
    assert_eq!(draw(&mut vfpu, VRNDF1), [0x3F85_2DF3, OLD, OLD, OLD]);
    assert_eq!(draw(&mut vfpu, VRNDF2), [0x4061_8A01, OLD, OLD, OLD]);
}

#[test]
fn a_vector_gets_its_last_lane_first() {
    let mut vfpu = with_seed(1);
    let expected = [0x4068_A3E1, 0x6125_E0A7, 0x2061_8A01, 0x5_2DF3];
    assert_eq!(draw(&mut vfpu, VRNDI | QUAD), expected);
    let mut vfpu = with_seed(1);
    assert_eq!(
        draw(&mut vfpu, VRNDI | PAIR),
        [0x2061_8A01, 0x5_2DF3, OLD, OLD]
    );
    let expected = [0x761C_1DCB, 0x4068_A3E1, 0x6125_E0A7, OLD];
    assert_eq!(draw(&mut vfpu, VRNDI | TRIPLE), expected);
}

#[test]
fn only_the_last_lane_uses_the_destination_prefix() {
    let mut vfpu = with_seed(1);
    draw(&mut vfpu, VRNDI | QUAD);
    draw(&mut vfpu, VRNDF1 | QUAD);
    // vpfxs -x, |y|, 1, 0 and vpfxd 0:1, 0:1, m, -1:1
    run(&mut vfpu, &[vpfxs(0x1_C2D4), vpfxd(0x4C5)]);
    let expected = [0x9E08_A489, 0x41E8_C96D, 0xDD5F_93A4, 0x3F80_0000];
    assert_eq!(draw(&mut vfpu, VRNDI | QUAD), expected);
}

#[test]
fn unknown_forms_stop() {
    // An operand for vrndi, a pair for vrnds, and a prefix S for vrnds
    assert!(stops(&mut Vfpu::new(), VRNDI | 4 << 8));
    assert!(stops(&mut Vfpu::new(), VRNDS | PAIR));
    let mut vfpu = Vfpu::new();
    run(&mut vfpu, &[vpfxs(0x1_00E4)]);
    assert!(stops(&mut vfpu, VRNDS | SINGLE));
}
