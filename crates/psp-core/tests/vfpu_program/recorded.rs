//! The registers of our VFPU recorder before its first calculation with a matrix or a quad.
//! See docs/testing.md#recording-of-the-vfpu

use super::*;

/// The prefixes S, T and D without an effect.
pub const NONE: [u32; 3] = [0xE4, 0xE4, 0];

/// The registers of matrix 2 before each instruction: 100, 200, 300 and 400.
pub const BEFORE: [u32; 4] = [0x42C8_0000, 0x4348_0000, 0x4396_0000, 0x43C8_0000];
/// Matrix 0 and then matrix 1, one column after the other.
pub const OPERANDS: [u32; 32] = [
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
pub fn recorded(instruction: u32, condition: u32, [s, t, d]: [u32; 3]) -> [[u32; 4]; 4] {
    let mut vfpu = Vfpu::new();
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
