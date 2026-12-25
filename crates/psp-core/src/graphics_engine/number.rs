//! The numbers of the GE. They have 16 bits.
//! See docs/hardware/graphics-engine.md#precision-of-the-matrices

/// The bits of an `f32` that the GE does not have.
const LOST_BITS: u32 = 0xFF;
/// An `f64` has 52 bits after the first one, and the GE has 15.
const LOST_PRODUCT_BITS: u32 = 52 - 15;

/// Removes the last bits. The GE has no numbers below 2^-126.
fn shorten(number: f32) -> f32 {
    if number.is_subnormal() {
        return 0.0;
    }
    f32::from_bits(number.to_bits() & !LOST_BITS)
}

pub fn multiply(first: f32, second: f32) -> f32 {
    // An f64 has all bits of this product.
    let product = f64::from(shorten(first)) * f64::from(shorten(second));
    let short = product.to_bits() >> LOST_PRODUCT_BITS << LOST_PRODUCT_BITS;
    shorten(f64::from_bits(short) as f32)
}

/// The smaller number first loses the bits below the last bit of the larger one.
pub fn add(first: f32, second: f32) -> f32 {
    let (first, second) = (shorten(first), shorten(second));
    let largest = first.abs().max(second.abs());
    if largest == 0.0 || !largest.is_finite() {
        return first + second;
    }
    let exponent = (largest.to_bits() >> 23).cast_signed() - 127;
    let last_bit = 2.0_f64.powi(exponent - 15);
    let digits = |number: f32| (f64::from(number) / last_bit).trunc();
    shorten(((digits(first) + digits(second)) * last_bit) as f32)
}
