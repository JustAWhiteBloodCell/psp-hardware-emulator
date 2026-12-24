//! See docs/hardware/vfpu.md#registers. The values are from the console results in
//! `undefined` and `overlap` of pspautotests.

mod vfpu_program;

use vfpu_program::*;

/// The numbers of the registers that changed, in columns.
fn changed(instruction: u32) -> Vec<(u32, u32)> {
    let mut vfpu = numbered();
    run(&mut vfpu, &[instruction]);
    let mut result = Vec::new();
    for place in 0..128 {
        let (matrix, column, row) = (place >> 4, place >> 2 & 3, place & 3);
        let value = get(&mut vfpu, single(matrix, column, row));
        let name = matrix * 100 + column * 10 + row;
        if value != 1000 + name {
            result.push((name, value));
        }
    }
    result
}

fn values(instruction: u32) -> Vec<u32> {
    changed(instruction)
        .into_iter()
        .map(|(_, value)| value)
        .collect()
}

#[test]
fn each_single_register_has_its_own_number() {
    let mut vfpu = numbered();
    assert_eq!(get(&mut vfpu, 0x66), 1123);
    assert_eq!(get(&mut vfpu, 0x7F), 1733);
}

#[test]
fn a_vector_is_a_part_of_a_column() {
    // vmov.p C000, C102. vmov.t C001, C100. vmov.q C730, C100
    let pair = changed(vmov(PAIR, 0x00, 0x44));
    assert_eq!(pair, [(0, 1102), (1, 1103)]);
    let triple = changed(vmov(TRIPLE, 0x40, 0x04));
    assert_eq!(triple, [(1, 1100), (2, 1101), (3, 1102)]);
    let quad = changed(vmov(QUAD, 0x1F, 0x04));
    assert_eq!(quad, [(730, 1100), (731, 1101), (732, 1102), (733, 1103)]);
}

#[test]
fn bit_5_of_a_vector_number_selects_a_row() {
    // vmov.p R000, R120. vmov.t R011, C100. vmov.q C000, R103
    let pair = changed(vmov(PAIR, 0x20, 0x64));
    assert_eq!(pair, [(0, 1120), (10, 1130)]);
    let triple = changed(vmov(TRIPLE, 0x61, 0x04));
    assert_eq!(triple, [(11, 1100), (21, 1101), (31, 1102)]);
    let quad = changed(vmov(QUAD, 0x00, 0x27));
    assert_eq!(quad, [(0, 1103), (1, 1113), (2, 1123), (3, 1133)]);
}

#[test]
fn a_move_reads_all_values_before_it_writes() {
    // vmov.t C001, C000. vmov.t C000, C001. vmov.q R000, C000
    assert_eq!(
        changed(vmov(TRIPLE, 0x40, 0x00)),
        [(1, 1000), (2, 1001), (3, 1002)]
    );
    assert_eq!(
        changed(vmov(TRIPLE, 0x00, 0x40)),
        [(0, 1001), (1, 1002), (2, 1003)]
    );
    assert_eq!(
        changed(vmov(QUAD, 0x20, 0x00)),
        [(10, 1001), (20, 1002), (30, 1003)]
    );
}

#[test]
fn a_matrix_move_copies_columns() {
    let moved = changed(vmmov(PAIR, 0x00, 0x04));
    assert_eq!(moved, [(0, 1100), (1, 1101), (10, 1110), (11, 1111)]);
    let quad = changed(vmmov(QUAD, 0x00, 0x04));
    assert_eq!(quad.len(), 16);
    assert!(quad.iter().all(|(name, value)| *value == 1100 + name));
}

#[test]
fn the_columns_of_a_matrix_continue_at_column_0() {
    assert_eq!(
        values(vmmov(TRIPLE, 0x00, 0x06)),
        [1120, 1121, 1122, 1130, 1131, 1132, 1100, 1101, 1102]
    );
    assert_eq!(values(vmmov(PAIR, 0x00, 0x07)), [1130, 1131, 1100, 1101]);
    assert_eq!(
        values(vmmov(QUAD, 0x00, 0x05))[8..],
        [1130, 1131, 1132, 1133, 1100, 1101, 1102, 1103]
    );
}

#[test]
fn bit_6_of_a_matrix_number_selects_a_different_first_row() {
    assert_eq!(
        values(vmmov(TRIPLE, 0x00, 0x46)),
        [1121, 1122, 1123, 1131, 1132, 1133, 1101, 1102, 1103]
    );
    assert_eq!(values(vmmov(PAIR, 0x00, 0x45)), [1112, 1113, 1122, 1123]);
    assert_eq!(
        values(vmmov(QUAD, 0x00, 0x44))[..8],
        [1102, 1103, 1100, 1101, 1112, 1113, 1110, 1111]
    );
}

#[test]
fn bit_5_of_a_matrix_number_selects_the_transposed_matrix() {
    assert_eq!(
        values(vmmov(TRIPLE, 0x00, 0x26)),
        [1102, 1112, 1122, 1103, 1113, 1123, 1100, 1110, 1120]
    );
    assert_eq!(values(vmmov(PAIR, 0x00, 0x27)), [1103, 1113, 1100, 1110]);
    assert_eq!(
        values(vmmov(QUAD, 0x00, 0x64))[..8],
        [1120, 1130, 1100, 1110, 1121, 1131, 1101, 1111]
    );
}

#[test]
fn an_unknown_overlap_of_matrices_stops() {
    // The assembler refuses vmmov.q M000, E000 and vmmov.p M000, M010.
    assert!(stops(&mut numbered(), vmmov(QUAD, 0x00, 0x20)));
    assert!(stops(&mut numbered(), vmmov(PAIR, 0x00, 0x01)));
    // The same matrix, and matrices with no common register, have no problem.
    assert_eq!(changed(vmmov(QUAD, 0x00, 0x00)), []);
    // vmmov.p M000, M022
    let other_corner = values(vmmov(PAIR, 0x00, 0x42));
    assert_eq!(other_corner, [1022, 1023, 1032, 1033]);
}

#[test]
fn unknown_instructions_stop() {
    // vmmov.s, unknown functions with one and two operands, `vsync 5` and `mfv` with bit 8
    let unknown = [0xF380_0400, 0xD00F_0000, 0x6180_8080, 0xFFFF_0005];
    for instruction in unknown.into_iter().chain([mfv(1 << 8), 0x4800_0000]) {
        assert!(stops(&mut numbered(), instruction), "{instruction:#010x}");
    }
}
