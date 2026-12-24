//! The operands that the recorder calculated. See tools/vfpu_record/README.md#file-format

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Spread,
    Fixed,
    Random,
}

/// The operand with this number.
pub fn operand(kind: Kind, base: u32, step: u32, number: u32) -> u32 {
    let spread = base
        .wrapping_add(number.wrapping_mul(step))
        .wrapping_add(mix(number) & step.wrapping_sub(1));
    match kind {
        Kind::Spread => spread,
        // The number has 24 bits or less, so the fraction is exact.
        Kind::Fixed => ((f64::from(spread) / 8_388_608.0) as f32).to_bits(),
        Kind::Random => base | mix(number.wrapping_add(1)) & step,
    }
}

/// The last step of `MurmurHash3`.
fn mix(value: u32) -> u32 {
    let value = (value ^ value >> 16).wrapping_mul(0x85EB_CA6B);
    let value = (value ^ value >> 13).wrapping_mul(0xC2B2_AE35);
    value ^ value >> 16
}

#[test]
fn the_operands_are_those_of_the_recorder() {
    // tools/vfpu_record/recording.py calculated these numbers.
    for (kind, base, step, number, expected) in [
        (Kind::Spread, 0x3F80_0000, 0x0000_0010, 0, 0x3F80_0000),
        (Kind::Spread, 0x3F80_0000, 0x0000_0010, 1, 0x3F80_0017),
        (Kind::Spread, 0x3F80_0000, 0x0000_0010, 2, 0x3F80_0026),
        (Kind::Fixed, 0x0000_0000, 0x0000_0010, 1, 0x3638_0000),
        (Kind::Fixed, 0x0000_0000, 0x0000_0010, 524287, 0x3F7F_FFF8),
        (Kind::Random, 0x3800_0000, 0x87FF_FFFF, 0, 0x394E_28B7),
        (Kind::Random, 0x3800_0000, 0x87FF_FFFF, 1, 0x38F4_C306),
    ] {
        let operand = operand(kind, base, step, number);
        assert_eq!(operand, expected, "{kind:?} {number}");
    }
}
