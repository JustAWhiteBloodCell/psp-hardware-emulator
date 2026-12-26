//! Instructions that use the prefixes only in a part of their work. The operands and results are
//! from our recording of a PSP-1001. See docs/testing.md#recording-of-the-vfpu.

mod vfpu_program;

use vfpu_program::*;

const VCMOVT: u32 = 0xD2A0_0000;
const VCMOVF: u32 = 0xD2A8_0000;
const EACH_LANE: u32 = 6 << 16;

const NONE: [u32; 3] = [0xE4, 0xE4, 0];
const NEGATIVE_Y: u32 = 0x2_00E4;
const REVERSED: u32 = 0x1B;

/// The registers of matrix 2 before each instruction: 100, 200, 300 and 400.
const BEFORE: [u32; 4] = [0x42C8_0000, 0x4348_0000, 0x4396_0000, 0x43C8_0000];
/// Matrix 0 and then matrix 1, one column after the other.
const OPERANDS: [u32; 32] = [
    0x394E_28B7,
    0x38F4_C306,
    0xBDF0_B427,
    0x3C9C_B285,
    0xBC0D_53CD,
    0x3CEB_4D08,
    0x38C9_AEC4,
    0x3939_650B,
    0xBA7C_2913,
    0xB925_0490,
    0xBBA0_FE04,
    0x3C88_AD73,
    0xBDBB_7D92,
    0xBFEB_D3F1,
    0xBC1A_D845,
    0x3D25_53BC,
    0xB8D0_9EE8,
    0xBE04_5317,
    0xB9F1_5514,
    0xBA4B_0921,
    0xBA12_6165,
    0x384B_F136,
    0xB9B8_3C8C,
    0xBBC4_E9EF,
    0x3F73_D73A,
    0xB9CF_699D,
    0x3D1F_96A8,
    0x3A89_C4E0,
    0x3EEA_FD9A,
    0xB93E_3FCD,
    0x3AF6_B95B,
    0xBA4A_A778,
];

/// The four columns of matrix 2.
fn recorded(instruction: u32, condition: u32, [s, t, d]: [u32; 3]) -> [[u32; 4]; 4] {
    let mut vfpu = psp_core::vfpu::Vfpu::new();
    let at = |number: u32| single(number / 16, number / 4 % 4, number % 4);
    for (number, value) in (0..).zip(OPERANDS) {
        set(&mut vfpu, at(number), value);
    }
    for number in 0..16 {
        set(&mut vfpu, at(32 + number), BEFORE[number as usize % 4]);
    }
    set_control(&mut vfpu, CONDITION, condition);
    run(&mut vfpu, &[vpfxs(s), vpfxt(t), vpfxd(d), instruction]);
    std::array::from_fn(|column| {
        std::array::from_fn(|row| get(&mut vfpu, at(32 + (column * 4 + row) as u32)))
    })
}

#[test]
fn vcmov_uses_the_prefix_t_for_the_old_values() {
    let moved = |t| recorded(VCMOVT | EACH_LANE | QUAD | 8, 5, [0xE4, t, 0])[0];
    let [x, _, z, _] = OPERANDS[..4] else {
        panic!("the vector has four lanes");
    };
    assert_eq!(moved(0xE4), [x, BEFORE[1], z, BEFORE[3]]);
    assert_eq!(moved(NEGATIVE_Y), [x, BEFORE[1] | SIGN, z, BEFORE[3]]);
    assert_eq!(moved(REVERSED), [x, BEFORE[2], z, BEFORE[0]]);
}

#[test]
fn vcmov_uses_the_prefix_d_for_all_lanes() {
    let not_moved = |d| recorded(VCMOVF | QUAD | 8, 0x3F, [0xE4, 0xE4, d])[0];
    assert_eq!(not_moved(0x001), [ONE, BEFORE[1], BEFORE[2], BEFORE[3]]);
    assert_eq!(not_moved(0x040), [BEFORE[0], BEFORE[1], BEFORE[2], ONE]);
    let moved = recorded(VCMOVT | QUAD | 8, 0x3F, [0xE4, 0xE4, 0x200])[0];
    assert_eq!(moved, [OPERANDS[0], BEFORE[1], OPERANDS[2], OPERANDS[3]]);
}

#[test]
fn vcmov_of_a_short_vector_with_the_prefix_t_or_d_stops() {
    for prefix in [vpfxt(REVERSED), vpfxd(1)] {
        let mut vfpu = numbered();
        run(&mut vfpu, &[prefix]);
        assert!(stops(&mut vfpu, VCMOVT | PAIR | 4 << 8), "{prefix:#x}");
    }
}

/// The last column of the result with these prefixes. The other columns must be the same as
/// without prefixes.
fn last_column(instruction: u32, prefixes: [u32; 3]) -> [u32; 4] {
    let normal = recorded(instruction, 0, NONE);
    let changed = recorded(instruction, 0, prefixes);
    assert_eq!(changed[..3], normal[..3], "{prefixes:x?}");
    changed[3]
}

#[test]
fn only_the_last_number_of_vmmul_uses_the_prefixes() {
    const VMMUL: u32 = 0xF004_A088;
    let [x, y, z] = [0x3928_92A8, 0x3AC0_FC19, 0xBD5C_F52C];
    for (prefixes, last) in [
        (NONE, 0x3C0F_D720),
        ([NEGATIVE_Y, 0xE4, 0], 0x3C0F_D764),
        ([REVERSED, 0xE4, 0], 0x3C97_9DA8),
        ([0xE4, NEGATIVE_Y, 0], 0x3C0F_D764),
        ([0xE4, REVERSED, 0], 0x3C97_9DA8),
        ([0xE4, 0xE4, 0x100], BEFORE[3]),
        ([0xE4, 0xE4, 0xE00], 0x3C0F_D720),
    ] {
        let column = last_column(VMMUL, prefixes);
        assert_eq!(column, [x, y, z, last], "{prefixes:x?}");
    }
}

#[test]
fn only_the_last_column_of_vmscl_uses_the_prefixes() {
    const VMSCL: u32 = 0xF204_8088;
    let [x, y, z, w] = [0x3718_CA68, 0x3940_2E96, 0x357C_5FAC, 0xB686_BAA8];
    for (prefixes, expected) in [
        (NONE, [x, y, z, w]),
        ([NEGATIVE_Y, 0xE4, 0], [x, y | SIGN, z, w]),
        ([REVERSED, 0xE4, 0], [w, z, y, x]),
        ([0xE4, NEGATIVE_Y, 0], [x, y | SIGN, z, w]),
        ([0xE4, REVERSED, 0], [x, y, z, w]),
        ([0xE4, 0xE4, 0x200], [x, BEFORE[1], z, w]),
        ([0xE4, 0xE4, 0x040], [x, y, z, 0]),
    ] {
        let column = last_column(VMSCL, prefixes);
        assert_eq!(column, expected, "{prefixes:x?}");
    }
}

#[test]
fn only_the_last_column_of_vmmov_uses_the_prefixes() {
    let [x, y, z, w] = [0xBDBB_7D92, 0xBFEB_D3F1, 0xBC1A_D845, 0x3D25_53BC];
    for (prefixes, expected) in [
        ([NEGATIVE_Y, 0xE4, 0], [x, y ^ SIGN, z, w]),
        ([REVERSED, 0xE4, 0], [w, z, y, x]),
        ([0xE4, REVERSED, 0], [x, y, z, w]),
        ([0xE4, 0xE4, 0x800], [x, y, z, BEFORE[3]]),
        ([0xE4, 0xE4, 0x001], [0, y, z, w]),
    ] {
        let column = last_column(vmmov(QUAD, 8, 0), prefixes);
        assert_eq!(column, expected, "{prefixes:x?}");
    }
}

#[test]
fn only_the_last_column_of_vmidt_uses_the_prefixes() {
    const VMIDT: u32 = 0xF383_8088;
    for (prefixes, expected) in [
        ([NEGATIVE_Y, 0xE4, 0], [0, SIGN, 0, ONE]),
        ([REVERSED, 0xE4, 0], [0, 0, 0, ONE]),
        ([0xE4, NEGATIVE_Y, 0], [0, 0, 0, ONE]),
        ([0xE4, 0xE4, 0x800], [0, 0, 0, BEFORE[3]]),
    ] {
        assert_eq!(last_column(VMIDT, prefixes), expected, "{prefixes:x?}");
    }
}

#[test]
fn only_the_last_lane_of_vcrsp_uses_the_prefix_s() {
    const VCRSP: u32 = 0xF284_8008;
    let [x, y] = [0xBC78_D641, 0x3745_AC7A];
    for (prefixes, z) in [
        (NONE, 0xB7D5_06E1),
        ([NEGATIVE_Y, 0xE4, 0], 0xB7D5_38BF),
        // -Sz * Tx + Sx * Tz
        ([REVERSED, 0xE4, 0], 0xB745_AC7A),
        ([0xE4, 0xE4, 0x100], BEFORE[2]),
        // The console ignored these prefixes T.
        ([0xE4, NEGATIVE_Y, 0], 0xB7D5_06E1),
        ([0xE4, REVERSED, 0], 0xB7D5_06E1),
    ] {
        let result = recorded(VCRSP, 0, prefixes)[0];
        assert_eq!(result, [x, y, z, BEFORE[3]], "{prefixes:x?}");
    }
}

#[test]
fn only_the_last_lane_of_vqmul_uses_the_prefix_s() {
    const VQMUL: u32 = 0xF284_8088;
    let [x, y, z] = [0xBC78_DEE0, 0xBB21_39A9, 0x386E_5D67];
    for (prefixes, w) in [
        (NONE, 0xB861_B62A),
        ([NEGATIVE_Y, 0xE4, 0], 0xB8B0_1D15),
        ([REVERSED, 0xE4, 0], 0xBC78_CE77),
        ([0xE4, 0xE4, 0x001], 0),
        ([0xE4, NEGATIVE_Y, 0], 0xB861_B62A),
        ([0xE4, REVERSED, 0], 0xB861_B62A),
    ] {
        let result = recorded(VQMUL, 0, prefixes)[0];
        assert_eq!(result, [x, y, z, w], "{prefixes:x?}");
    }
}

/// The recording has only two prefixes T, for a triple and for a quad. See
/// docs/hardware/vfpu.md#prefix-t-of-vcrsp-and-vqmul
#[test]
fn a_prefix_t_that_is_not_in_the_recording_gives_a_warning() {
    const NEGATIVE_X: u32 = 0x1_00E4;
    for (size, prefix, count) in [
        (TRIPLE, NEGATIVE_X, 2),
        (QUAD, NEGATIVE_X, 2),
        (PAIR, REVERSED, 2),
        (TRIPLE, REVERSED, 0),
        (QUAD, NEGATIVE_Y, 0),
        (QUAD, NONE[1], 0),
    ] {
        let instruction = 0xF280_0000 | size | 8 << 16 | 4 << 8;
        let mut expected = numbered_floats();
        run(&mut expected, &[instruction, instruction]);
        let mut vfpu = numbered_floats();
        run(
            &mut vfpu,
            &[vpfxt(prefix), instruction, vpfxt(prefix), instruction],
        );
        for register in 0..128 {
            assert_eq!(get(&mut vfpu, register), get(&mut expected, register));
        }
        let warnings: Vec<_> = vfpu.warnings().iter().map(|w| (w.value, w.count)).collect();
        let is_correct = warnings == [(prefix, count)] || warnings.is_empty() && count == 0;
        assert!(is_correct, "{size:#x} {prefix:#x}: {warnings:x?}");
    }
}

#[test]
fn vcrsp_and_vqmul_stop_at_a_constant_or_an_absolute_value_in_the_prefix_t() {
    const ABSOLUTE_X: u32 = 0x1E4;
    const CONSTANT_W: u32 = 0x80E4;
    for size in [TRIPLE, QUAD] {
        for prefix in [ABSOLUTE_X, CONSTANT_W, REVERSED | CONSTANT_W] {
            let mut vfpu = numbered();
            run(&mut vfpu, &[vpfxt(prefix)]);
            assert!(stops(&mut vfpu, 0xF280_0000 | size | 8 << 16 | 4 << 8));
        }
    }
}
