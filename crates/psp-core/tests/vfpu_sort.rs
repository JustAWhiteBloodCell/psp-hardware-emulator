//! See docs/hardware/vfpu.md#instructions-that-mix-the-lanes. The values are from the console
//! results in `specials` and `prefix_consume` of pspautotests.

mod vfpu_program;

use vfpu_program::*;

const VSRT1: u32 = 0xD040_0000;
const VSRT2: u32 = 0xD041_0000;
const VBFY1: u32 = 0xD042_0000;
const VBFY2: u32 = 0xD043_0000;
const VSOCP: u32 = 0xD045_0000;
const VSRT3: u32 = 0xD048_0000;
const VSRT4: u32 = 0xD049_0000;

const TWO: u32 = 0x4000_0000;
const THREE: u32 = 0x4040_0000;
const LARGE_NAN: u32 = 0x7FBF_FFFF;
const SMALL: u32 = 0x0001_16C2;

#[test]
fn vsrt_sorts_pairs_of_lanes() {
    let s = [THREE, LARGE_NAN, ONE, TWO];
    let sorted = |opcode| one(opcode | QUAD, s);
    assert_eq!(sorted(VSRT1), [THREE, LARGE_NAN, ONE, TWO]);
    assert_eq!(sorted(VSRT2), [TWO, ONE, LARGE_NAN, THREE]);
    assert_eq!(sorted(VSRT3), [LARGE_NAN, THREE, TWO, ONE]);
    assert_eq!(sorted(VSRT4), [THREE, LARGE_NAN, ONE, TWO]);
}

#[test]
fn vsrt_gives_one_operand_twice_if_the_two_are_equal() {
    let s = [SIGN | SMALL, SMALL, SIGN, 0];
    let sorted = |opcode| one(opcode | QUAD, s);
    assert_eq!(sorted(VSRT1), [s[0], s[0], s[2], s[2]]);
    assert_eq!(sorted(VSRT2), [s[0], s[1], s[1], s[0]]);
    assert_eq!(sorted(VSRT3), [s[1], s[1], s[3], s[3]]);
    assert_eq!(sorted(VSRT4), [s[3], s[2], s[2], s[3]]);
}

#[test]
fn vbfy_adds_and_subtracts_pairs_of_lanes() {
    let s = numbers([1.0, 2.0, 3.0, 4.0]);
    assert_eq!(one(VBFY1 | QUAD, s), numbers([3.0, -1.0, 7.0, -1.0]));
    assert_eq!(one(VBFY2 | QUAD, s), numbers([4.0, 6.0, -2.0, -2.0]));
    let [sum, difference] = numbers([3.0, -1.0]);
    assert_eq!(one(VBFY1 | PAIR, s), [sum, difference, OLD, OLD]);
    let zeros = [SIGN, 0, SIGN, 0];
    assert_eq!(one(VBFY1 | QUAD, zeros), [0, SIGN, 0, SIGN]);
    assert_eq!(one(VBFY2 | QUAD, zeros), [SIGN, 0, 0, 0]);
}

#[test]
fn vsocp_gives_each_lane_and_its_difference_from_1() {
    let half = 0x3F00_0000;
    let quarter = 0x3E80_0000;
    let s = [quarter, THREE, OLD, OLD];
    assert_eq!(one(VSOCP | PAIR, s), [0x3F40_0000, quarter, 0, ONE]);
    let s = [LARGE_NAN, half, OLD, OLD];
    assert_eq!(one(VSOCP | PAIR, s), [NAN, NAN, half, half]);
    assert_eq!(one(VSOCP, s), [NAN, NAN, OLD, OLD]);
}

#[test]
fn these_instructions_use_the_destination_prefix() {
    let keep_first = [vpfxd(0x100)];
    let s = numbers([1.0, 2.0, 3.0, 4.0]);
    for opcode in [VSRT1, VSRT2, VSRT3, VSRT4, VBFY1, VBFY2] {
        assert_eq!(one_with(&keep_first, opcode | QUAD, s)[0], OLD);
    }
}

#[test]
fn a_source_prefix_or_an_unknown_size_stops_these_instructions() {
    for opcode in [VSRT1, VSRT2, VSRT3, VSRT4, VBFY1, VBFY2, VSOCP] {
        let size = if opcode == VSOCP { PAIR } else { QUAD };
        for prefix in [vpfxs(0x1B), vpfxt(0x1B)] {
            let mut vfpu = numbered();
            run(&mut vfpu, &[prefix]);
            assert!(stops(&mut vfpu, opcode | size | 4 << 8), "{opcode:#x}");
        }
        assert!(stops(&mut numbered(), opcode | TRIPLE | 4 << 8));
    }
}
