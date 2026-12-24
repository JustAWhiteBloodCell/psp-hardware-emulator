//! See docs/hardware/vfpu.md#control-registers. The values are from the console results in
//! `prefix_ctrl`, `undefined` and `vrnd` of pspautotests.

mod vfpu_program;

use psp_core::vfpu::Vfpu;
use vfpu_program::*;

/// Writes a control register and reads it again.
fn kept(control: u32, value: u32) -> u32 {
    let mut vfpu = Vfpu::new();
    set_control(&mut vfpu, control, value);
    get_control(&mut vfpu, control)
}

#[test]
fn only_the_bits_that_exist_stay() {
    assert_eq!(kept(PREFIX_S, 0xFFFF_FFFF), 0x000F_FFFF);
    assert_eq!(kept(PREFIX_T, 0xFFFF_FFFF), 0x000F_FFFF);
    assert_eq!(kept(PREFIX_D, 0xFFFF_FFFF), 0xFFF);
    assert_eq!(kept(CONDITION, 0xFFFF_FFFF), 0x3F);
    assert_eq!(kept(PREFIX_S, 0xFFF0_0000), 0);
    assert_eq!(kept(PREFIX_D, 0xFFFF_FF00), 0xF00);
}

#[test]
fn a_random_register_is_always_a_number_from_1_to_2() {
    assert_eq!(kept(RANDOM, 0x0000_0001), 0x3F80_0001);
    assert_eq!(kept(RANDOM + 1, 0x9ABC_DEF0), 0x3F8C_DEF0);
    assert_eq!(kept(RANDOM + 7, 0xFFFF_FFFF), 0x3F8F_FFFF);
}

#[test]
fn the_revision_is_constant() {
    assert_eq!(get_control(&mut Vfpu::new(), REVISION), 0x7772_CEAB);
    assert!(stops(&mut Vfpu::new(), mtvc(REVISION)));
}

#[test]
fn register_132_accepts_only_0() {
    assert_eq!(kept(4, 0), 0);
    assert!(Vfpu::new().execute(mtvc(4), 1).is_err());
}

#[test]
fn other_control_registers_read_as_0_and_a_write_stops() {
    for control in [5, 6, 16, 20, 31, 64, 127] {
        assert_eq!(get_control(&mut Vfpu::new(), control), 0, "{control}");
        assert!(stops(&mut Vfpu::new(), mtvc(control)), "{control}");
    }
}

#[test]
fn a_reset_gives_prefixes_without_effect() {
    let mut vfpu = Vfpu::new();
    assert_eq!(get_control(&mut vfpu, PREFIX_S), 0xE4);
    assert_eq!(get_control(&mut vfpu, PREFIX_T), 0xE4);
    assert_eq!(get_control(&mut vfpu, PREFIX_D), 0);
}

#[test]
fn the_prefix_instructions_write_the_control_registers() {
    let mut vfpu = Vfpu::new();
    // vpfxs -y, |w|, 2, -1/3. vpfxt 1, 1/2, 3, 0. vpfxd 0:1, m, -1:1, m
    run(&mut vfpu, &[vpfxs(0x9_CA6D), vpfxt(0xF40D), vpfxd(0xA31)]);
    assert_eq!(get_control(&mut vfpu, PREFIX_S), 0x9_CA6D);
    assert_eq!(get_control(&mut vfpu, PREFIX_T), 0xF40D);
    assert_eq!(get_control(&mut vfpu, PREFIX_D), 0xA31);
}

/// `vmfvc S000, control`
fn vmfvc(control: u32) -> u32 {
    0xD050_8000 | control << 8
}

/// `vmtvc control, S000`
fn vmtvc(control: u32) -> u32 {
    0xD051_0080 | control
}

#[test]
fn a_vector_register_can_also_read_and_write_a_control_register() {
    let mut vfpu = numbered();
    run(&mut vfpu, &[vmfvc(REVISION)]);
    assert_eq!(get(&mut vfpu, 0), 0x7772_CEAB);
    set(&mut vfpu, 0, 0x25);
    run(&mut vfpu, &[vmtvc(CONDITION)]);
    assert_eq!(get_control(&mut vfpu, CONDITION), 0x25);
}

#[test]
fn unknown_effects_of_these_moves_on_a_prefix_stop() {
    assert!(stops(&mut numbered(), vmtvc(PREFIX_S)));
    for instruction in [vmfvc(CONDITION), vmtvc(CONDITION)] {
        let mut vfpu = numbered();
        run(&mut vfpu, &[vpfxd(0xF00)]);
        assert!(stops(&mut vfpu, instruction));
    }
}
