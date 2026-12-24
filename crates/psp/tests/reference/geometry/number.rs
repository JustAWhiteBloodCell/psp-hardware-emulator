//! The numbers of the GE. See docs/hardware/graphics-engine.md#precision-of-the-matrices

/// A zero has no exponent.
pub fn exponent(number: f32) -> Option<i32> {
    let bits = (number.to_bits() >> 23 & 0xFF) as i32;
    (bits != 0).then_some(bits - 127)
}

/// The GE has numbers with 16 bits, and none below 2^-126.
pub fn shorten(number: f32) -> f32 {
    if exponent(number).is_none() {
        return 0.0;
    }
    f32::from_bits(number.to_bits() & 0xFFFF_FF00)
}
