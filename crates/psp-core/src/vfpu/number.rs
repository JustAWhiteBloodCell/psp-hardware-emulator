//! Calculations with one or two numbers. See docs/hardware/vfpu.md#arithmetic.

use crate::fpu::{
    arithmetic,
    float::{Computed, Format, INFINITY, Rounding, SIGN, is_nan, is_negative},
};

pub const NAN: u32 = 0x7F80_0001;
pub const ONE: u32 = 0x3F80_0000;
const SMALLEST_NORMAL: u32 = 0x0080_0000;

/// The status register of the FPU has no effect on the VFPU.
pub const FORMAT: Format = Format {
    rounding: Rounding::Nearest,
    flush: true,
    underflow_enabled: false,
};

/// An operand that is denormal counts as zero with the same sign.
pub fn flush(bits: u32) -> u32 {
    if bits & !SIGN < SMALLEST_NORMAL {
        bits & SIGN
    } else {
        bits
    }
}

pub fn add(s: u32, t: u32) -> u32 {
    let (sum, _) = arithmetic::add(flush(s), flush(t), FORMAT);
    if is_nan(sum) { NAN } else { sum }
}

pub fn subtract(s: u32, t: u32) -> u32 {
    add(s, t ^ SIGN)
}

pub fn multiply(s: u32, t: u32) -> u32 {
    scale(arithmetic::multiply, s, t)
}

pub fn divide(s: u32, t: u32) -> u32 {
    scale(arithmetic::divide, s, t)
}

/// A NaN from a product or quotient has the sign that a number would have.
fn scale(operation: fn(u32, u32, Format) -> Computed, s: u32, t: u32) -> u32 {
    let (result, _) = operation(flush(s), flush(t), FORMAT);
    if is_nan(result) {
        NAN | (s ^ t) & SIGN
    } else {
        result
    }
}

pub fn minimum(s: u32, t: u32) -> u32 {
    if order(s) < order(t) { s } else { t }
}

pub fn maximum(s: u32, t: u32) -> u32 {
    if order(s) > order(t) { s } else { t }
}

/// A NaN is after infinity with the same sign.
fn order(bits: u32) -> i32 {
    let magnitude = (flush(bits) & !SIGN) as i32;
    if is_negative(bits) {
        -magnitude
    } else {
        magnitude
    }
}

/// -1, 0 or 1.
pub fn sign(bits: u32) -> u32 {
    if flush(bits) & !SIGN == 0 {
        0
    } else {
        ONE | bits & SIGN
    }
}

/// The half-precision number is in the low 16 bits.
pub fn from_half(half: u32) -> u32 {
    const FRACTION_SHIFT: u32 = 13;
    const EXPONENT_DIFFERENCE: u32 = 127 - 15;
    let sign = (half & 0x8000) << 16;
    let fraction = half & 0x3FF;
    sign | match half >> 10 & 0x1F {
        0 => 0,
        // The fraction does not move, so it is not correct for a NaN.
        0x1F => INFINITY | fraction,
        exponent => (exponent + EXPONENT_DIFFERENCE) << 23 | fraction << FRACTION_SHIFT,
    }
}
