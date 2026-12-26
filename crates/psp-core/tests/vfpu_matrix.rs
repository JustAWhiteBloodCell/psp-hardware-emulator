//! See docs/hardware/vfpu.md#matrices. The values are from the console results in `undefined`,
//! `matrix`, `overlap_vcrsp`, `vector` and `prefix_consume` of pspautotests, from `vfpu-bugs.c` of
//! vfpu-docs, and from the console recordings in the PPSSPP issue. The products of `recorded` are
//! from our recording of a PSP-1001.

mod vfpu_program;

use psp_core::vfpu::Vfpu;
use vfpu_program::{recorded::*, *};

const VMMUL: u32 = 0xF000_0000;
const VTFM2: u32 = 0xF080_0000;
const VTFM3: u32 = 0xF100_0000;
const VTFM4: u32 = 0xF180_0000;
const VMSCL: u32 = 0xF200_0000;
const VCRSP: u32 = 0xF280_0000 | TRIPLE;
const VQMUL: u32 = 0xF280_0000 | QUAD;
const VMIDT: u32 = 0xF383_0000;
const VMZERO: u32 = 0xF386_0000;
const VMONE: u32 = 0xF387_0000;

const M100: u32 = 4 << 8;
const M200: u32 = 8 << 16;
/// The multiplication contains the number of the transposed first operand.
const E100: u32 = 0x24 << 8;
/// Bit 6 of a register number.
const SECOND_HALF: u32 = 0x40;

/// The registers of matrix 0 that an instruction changes, with their columns and rows.
fn changes(instruction: u32) -> Vec<(u32, u32, u32)> {
    let mut vfpu = numbered_floats();
    run(&mut vfpu, &[instruction]);
    let mut old = numbered_floats();
    let mut result = Vec::new();
    for column in 0..4 {
        for row in 0..4 {
            let number = single(0, column, row);
            let value = get(&mut vfpu, number);
            if value != get(&mut old, number) {
                result.push((column, row, value));
            }
        }
    }
    result
}

#[test]
fn vmmul_multiplies_two_matrices() {
    let pair = [
        (0, 0, 0x4A21_EED8),
        (0, 1, 0x4A22_145C),
        (1, 0, 0x4A23_4828),
        (1, 1, 0x4A23_6DFC),
    ];
    assert_eq!(changes(VMMUL | PAIR | E100 | M200), pair);
    let quad = [
        [0x3A9B_7390, 0xBB15_BA6C, 0x3714_68D0, 0xB885_9272],
        [0x3A10_2AA4, 0x3C35_6B96, 0x3902_2F66, 0xB987_D686],
        [0x386E_FC8E, 0xBAF1_8C69, 0xBDE5_AEF6, 0x3C9A_ED48],
        [0x3928_92A8, 0x3AC0_FC19, 0xBD5C_F52C, 0x3C0F_D720],
    ];
    // M200 = E000 * M100
    let instruction = VMMUL | QUAD | 0x20 << 8 | 4 << 16 | 8;
    assert_eq!(recorded(instruction, 0, NONE), quad);
}

#[test]
fn a_matrix_can_start_at_each_line() {
    let result = changes(VMMUL | TRIPLE | E100 | M200 | 2);
    let columns: Vec<_> = result.iter().map(|(column, ..)| *column).collect();
    assert_eq!(columns, [0, 0, 0, 2, 2, 2, 3, 3, 3]);
    assert_eq!(result[0], (0, 0, 0x4A78_2A78));
    assert_eq!(result[3], (2, 0, 0x4A74_19D8));
}

#[test]
fn vmscl_multiplies_a_matrix_by_a_number() {
    let result = changes(VMSCL | QUAD | M100 | M200 | 1);
    assert_eq!(result[0], (0, 0, 0x49A5_8700));
    assert_eq!(result[4], (1, 0, 0x49A1_2200));
    let mut vfpu = numbered_floats();
    run(&mut vfpu, &[VMSCL | QUAD | M100 | M200 | 4]);
    assert_eq!(
        get(&mut vfpu, 4),
        0x49A1_2200,
        "the source is the destination"
    );
}

#[test]
fn vmidt_vmzero_and_vmone_write_a_matrix() {
    let ones = |instruction| {
        let result = changes(instruction).into_iter();
        let ones = result.filter(|(.., value)| *value == ONE);
        ones.map(|(column, row, _)| (column, row))
            .collect::<Vec<_>>()
    };
    assert_eq!(ones(VMIDT | QUAD), [(0, 0), (1, 1), (2, 2), (3, 3)]);
    assert_eq!(ones(VMIDT | QUAD | 1), [(0, 3), (1, 0), (2, 1), (3, 2)]);
    assert_eq!(ones(VMIDT | TRIPLE | 0x43), [(0, 2), (1, 3), (3, 1)]);
    assert_eq!(ones(VMZERO | QUAD).len(), 0);
    assert_eq!(changes(VMZERO | PAIR).len(), 4);
    assert_eq!(ones(VMONE | TRIPLE | 0x22).len(), 9);
}

#[test]
fn vtfm_multiplies_a_matrix_and_a_vector() {
    // C200 = M000 * C100
    let [result, others @ ..] = recorded(VTFM4 | QUAD | 4 << 16 | 8, 0, NONE);
    let expected = [0x37CA_DE08, 0xBB73_34D3, 0x3723_EEF6, 0x3E73_C6FB];
    assert_eq!(result, expected);
    assert_eq!(others, [BEFORE; 3]);
}

#[test]
fn a_transform_replaces_the_missing_last_lane_with_1() {
    let bits = |instruction: u32| {
        let result = changes(instruction | M100 | M200).into_iter();
        result.map(|(.., bits)| bits).collect::<Vec<_>>()
    };
    assert_eq!(bits(VTFM2 | QUAD), [0x4A21_45F4, 0x4A22_BD1C]);
    let without_two = [0x49A1_4470, 0x49A2_BBC0, 0x49A4_3310];
    assert_eq!(bits(VTFM3 | SINGLE), without_two, "the second lane is 0");
    let homogeneous = [0x4A21_5730, 0x4A22_CE80, 0x4A24_45D0, 0x4A25_BD20];
    assert_eq!(bits(VTFM4 | PAIR), homogeneous, "the third lane is 0");
}

/// The first 2 or 3 columns of matrix 0 have these rows, and `C100` is the vector.
fn transformed(instruction: u32, rows: &[[f32; 3]], vector: [f32; 3]) -> [u32; 4] {
    let mut vfpu = Vfpu::new();
    for (row, values) in (0..).zip(rows) {
        for (column, value) in (0..).zip(values) {
            set(&mut vfpu, single(0, column, row), value.to_bits());
        }
    }
    let [x, y, z] = numbers(vector);
    set_column(&mut vfpu, 1, [x, y, z, 0]);
    set_column(&mut vfpu, 2, [0; 4]);
    run(&mut vfpu, &[instruction | 4 << 16 | 8]);
    column(&mut vfpu, 2)
}

const ROWS_OF_2: [[f32; 3]; 2] = [[1.0, 4.0, 0.0], [-3.0, 1.5, 0.0]];
const VECTOR_OF_2: [f32; 3] = [1.25, -3.5, 0.0];
const ROWS_OF_3: [[f32; 3]; 3] = [[1.0, 4.0, 0.1875], [-3.0, 1.5, -2.0], [2.0, 0.125, -0.625]];
const VECTOR_OF_3: [f32; 3] = [1.25, -2.75, 1.125];

#[test]
fn vhtfm_uses_1_as_the_last_lane() {
    let result = transformed(VTFM2, &ROWS_OF_2, VECTOR_OF_2);
    assert_eq!(result, numbers([-1.75, 6.5, 0.0, 0.0]));
    let result = transformed(VTFM3 | PAIR, &ROWS_OF_3, VECTOR_OF_3);
    assert_eq!(result, numbers([11.5, 1.0, 5.109375, 0.0]));
}

#[test]
fn vhtfm_writes_to_the_wrong_lanes_if_the_register_number_is_64_or_more() {
    let [x, y, _, _] = numbers([-1.75, 6.5, 0.0, 0.0]);
    let result = transformed(VTFM2 | SECOND_HALF, &ROWS_OF_2, VECTOR_OF_2);
    assert_eq!(result, [0, x, y, 0], "the correct lanes are 2 and 3");
    let [x, y, z] = numbers([11.5, 1.0, 5.109375]);
    let result = transformed(VTFM3 | PAIR | SECOND_HALF, &ROWS_OF_3, VECTOR_OF_3);
    assert_eq!(result, [z, 0, x, y], "the correct lanes are 1, 2 and 3");
}

#[test]
fn only_the_last_lane_of_a_transform_uses_the_prefixes() {
    let mut vfpu = Vfpu::new();
    let columns = [
        [1.5, -2.5, 3.5, -4.5],
        [10.0, 20.0, 30.0, 40.0],
        [0.25, 0.5, 0.75, 1.25],
        [100.0, 200.0, 300.0, 400.0],
    ];
    for (number, values) in (0..).zip(columns) {
        for (row, value) in (0..).zip(numbers(values)) {
            set(&mut vfpu, single(1, number, row), value);
        }
    }
    run(&mut vfpu, &CONSUMED);
    run(&mut vfpu, &[VTFM4 | QUAD | 5 << 16 | M100]);
    assert_eq!(column(&mut vfpu, 0), numbers([-110.0, 3000.0, 85.0, 0.0]));
}

#[test]
fn vcrsp_and_vqmul_calculate_products() {
    let product = |instruction| recorded(instruction | 4 << 16 | 8, 0, NONE)[0];
    let cross = [0xBC78_D641, 0x3745_AC7A, 0xB7D5_06E1, BEFORE[3]];
    assert_eq!(product(VCRSP), cross);
    let quaternion = [0xBC78_DEE0, 0xBB21_39A9, 0x386E_5D67, 0xB861_B62A];
    assert_eq!(product(VQMUL), quaternion);
}

#[test]
fn a_limit_changes_only_the_last_lane_of_vcrsp_and_vqmul() {
    let (s, t) = (
        numbers([1.5, -2.5, 3.5, -4.5]),
        numbers([10.0, 20.0, 30.0, 40.0]),
    );
    let [x, y] = numbers([-145.0, -10.0]);
    let limit = [vpfxd(0x55)];
    assert_eq!(two_with(&limit, VCRSP, s, t), [x, y, ONE, OLD]);
    let limited = numbers([-130.0, -200.0, 60.0, 0.0]);
    assert_eq!(two_with(&limit, VQMUL, s, t), limited);
}

#[test]
fn vcrsp_does_not_use_the_lane_that_has_no_effect() {
    let s = [0, ONE, INFINITY, 0];
    let t = numbers([1.0, 2.0, 3.0, 0.0]);
    let negative = SIGN | INFINITY;
    assert_eq!(two(VCRSP, s, t), [negative, INFINITY, SIGN | ONE, OLD]);
}

/// `C000` is 1 to 4 and `C100` is 101 to 104.
fn cross_with_overlap(registers: u32) -> [u32; 4] {
    let mut vfpu = Vfpu::new();
    set_column(&mut vfpu, 0, numbers([1.0, 2.0, 3.0, 4.0]));
    set_column(&mut vfpu, 1, numbers([101.0, 102.0, 103.0, 104.0]));
    run(&mut vfpu, &[VCRSP | registers]);
    column(&mut vfpu, 0)
}

#[test]
fn vcrsp_writes_the_last_lane_first() {
    let c100 = 4 << 16;
    let same = [0xC97E_1450, 0xC61F_6C00, 0xC2C8_0000, 0x4080_0000];
    assert_eq!(cross_with_overlap(c100), same);
    let next = [ONE, 0xC69D_C400, 0x4348_0000, 0xC2C8_0000];
    assert_eq!(cross_with_overlap(c100 | SECOND_HALF), next);
    let previous = [0xC625_B400, 0x4346_0000, 0xC2C6_0000, 0x4080_0000];
    assert_eq!(cross_with_overlap(c100 | SECOND_HALF << 8), previous);
}

#[test]
fn an_overlap_with_an_unknown_result_stops_the_machine() {
    let unknown = [
        VCRSP | M100,
        VQMUL | M200,
        VMMUL | QUAD | M200,
        VTFM4 | QUAD | M200,
        VMSCL | QUAD | M200 | 1,
    ];
    for instruction in unknown {
        assert!(stops(&mut numbered(), instruction), "{instruction:#010x}");
    }
}

#[test]
fn a_prefix_with_an_unknown_effect_stops_the_machine() {
    let prefixes = [vpfxs(0x1B), vpfxt(0x1B), vpfxd(1)];
    for opcode in [
        VMMUL | TRIPLE,
        VMSCL | TRIPLE,
        VMIDT | TRIPLE,
        VMZERO | QUAD,
        VMONE | QUAD,
    ] {
        for prefix in prefixes {
            let mut vfpu = numbered();
            run(&mut vfpu, &[prefix]);
            let registers = if opcode < VMIDT { M100 | M200 } else { 0 };
            let instruction = opcode | registers;
            assert!(stops(&mut vfpu, instruction), "{instruction:#010x}");
        }
    }
    // T has a constant in the lane `w`.
    let mut vfpu = numbered();
    run(&mut vfpu, &[vpfxt(0x80E4)]);
    assert!(stops(&mut vfpu, VQMUL | M100 | M200));
}
