//! See docs/hardware/vfpu.md#constants. The values are from the console results in `vfim`,
//! `undefined` and `prefix_consume` of pspautotests, and from the text of vfpu-docs. Our recording
//! of a PSP-1001 has the same results for `vcst` with the numbers 0, 1 and 19 to 31.

mod vfpu_program;

use psp_core::vfpu::Vfpu;
use vfpu_program::*;

const VIDT: u32 = 0xD003_0000;
const VZERO: u32 = 0xD006_0000;
const VONE: u32 = 0xD007_0000;
const VCST: u32 = 0xD060_0000;
const VIIM: u32 = 0xDF00_0000;
const VFIM: u32 = 0xDF80_0000;
const PI: u32 = 0x4049_0FDB;

fn load(instructions: &[u32]) -> [u32; 4] {
    let mut vfpu = Vfpu::new();
    set_column(&mut vfpu, 0, [OLD; 4]);
    run(&mut vfpu, instructions);
    column(&mut vfpu, 0)
}

#[test]
fn vzero_and_vone_write_each_lane() {
    assert_eq!(load(&[VZERO | QUAD]), [0; 4]);
    assert_eq!(load(&[VZERO | PAIR]), [0, 0, OLD, OLD]);
    assert_eq!(load(&[VONE | TRIPLE]), [ONE, ONE, ONE, OLD]);
    assert_eq!(load(&[VONE]), [ONE, OLD, OLD, OLD]);
}

#[test]
fn vidt_writes_one_line_of_the_identity_matrix() {
    let line = |size, column| {
        let mut vfpu = numbered();
        run(&mut vfpu, &[VIDT | size | column]);
        [0, 1, 2, 3].map(|row| get(&mut vfpu, single(0, column, row)))
    };
    assert_eq!(line(QUAD, 0), [ONE, 0, 0, 0]);
    assert_eq!(line(QUAD, 2), [0, 0, ONE, 0]);
    assert_eq!(line(QUAD, 3), [0, 0, 0, ONE]);
    assert_eq!(line(PAIR, 1), [0, ONE, 1012, 1013]);
}

#[test]
fn a_negative_prefix_changes_the_constants_one_and_identity() {
    let limited = |opcode| {
        let [s, t, d] = CONSUMED;
        load(&[s, t, d, opcode | QUAD])
    };
    assert_eq!(limited(VONE), [0; 4], "-1, with the limit from 0 to 1");
    assert_eq!(limited(VIDT), [0; 4]);
    assert_eq!(limited(VZERO), [0; 4]);
}

#[test]
fn vcst_loads_one_of_19_constants() {
    let constant = |number: u32| load(&[VCST | QUAD | number << 16]);
    assert_eq!(constant(1), [0x7F7F_FFFF; 4], "the largest number");
    assert_eq!(constant(9), [PI; 4]);
    assert_eq!(constant(19), [0x3F5D_B3D7; 4], "sqrt(3) / 2");
}

#[test]
fn vcst_gives_0_for_the_numbers_without_a_constant() {
    for number in [0].into_iter().chain(20..32) {
        let loaded = load(&[VCST | QUAD | number << 16]);
        assert_eq!(loaded, [0; 4], "vcst {number}");
    }
}

#[test]
fn vcst_uses_only_the_destination_prefix() {
    let [s, t, d] = CONSUMED;
    assert_eq!(load(&[s, t, d, VCST | QUAD | 9 << 16]), [ONE; 4]);
}

#[test]
fn viim_loads_an_integer() {
    let integer = |immediate| load(&[VIIM | immediate])[0];
    assert_eq!(integer(0), 0);
    assert_eq!(integer(3), 3_f32.to_bits());
    assert_eq!(integer(0xFFFD), (-3_f32).to_bits());
    assert_eq!(integer(0x8000), (-32768_f32).to_bits());
}

#[test]
fn vfim_loads_a_half_precision_number() {
    let cases = [
        (0x0000, 0),
        (0x8000, SIGN),
        (0x03FF, 0),
        (0x8090, SIGN),
        (0x0400, 0x3880_0000),
        (0x3C00, ONE),
        (0x7BFF, 0x477F_E000),
        (0xFC00, SIGN | INFINITY),
        (0x7C01, NAN),
        (0xFDFF, 0xFF80_01FF),
    ];
    for (half, number) in cases {
        assert_eq!(load(&[VFIM | half])[0], number, "{half:#06x}");
    }
}

#[test]
fn an_immediate_can_go_to_each_register() {
    let mut vfpu = numbered();
    run(&mut vfpu, &[VIIM | single(7, 3, 3) << 16 | 5]);
    assert_eq!(get(&mut vfpu, single(7, 3, 3)), 5_f32.to_bits());
}

#[test]
fn the_destination_prefix_limits_an_immediate() {
    assert_eq!(load(&[vpfxd(1), VIIM | 5])[0], ONE);
    assert_eq!(load(&[vpfxd(0x100), VFIM | 0x3C00])[0], OLD);
}
