//! Half-precision numbers, in the low 16 bits. See docs/hardware/vfpu.md#half-precision-numbers.

use super::number::flush;
use crate::fpu::float::{INFINITY, SIGN, is_nan};

const SIGN_SHIFT: u32 = 16;
const FRACTION_SHIFT: u32 = 23 - 10;
const FRACTION_MASK: u32 = 0x3FF;
const INFINITY_HALF: u32 = 0x7C00;
const SMALLEST_NORMAL: u32 = 0x0400;
/// The difference between the exponents, as a half-precision number.
const EXPONENT_DIFFERENCE: u32 = (127 - 15) << 10;

pub fn to_single(half: u32) -> u32 {
    let sign = (half & 0x8000) << SIGN_SHIFT;
    let magnitude = half & 0x7FFF;
    sign | if magnitude < SMALLEST_NORMAL {
        0
    } else if magnitude < INFINITY_HALF {
        (magnitude + EXPONENT_DIFFERENCE) << FRACTION_SHIFT
    } else {
        // The fraction does not move, so it is not correct for a NaN.
        INFINITY | magnitude & FRACTION_MASK
    }
}

/// The low bits have no effect: this conversion does not round.
pub fn from_single(bits: u32) -> u32 {
    let sign = (bits & SIGN) >> SIGN_SHIFT;
    if is_nan(bits) {
        return sign | INFINITY_HALF | bits & FRACTION_MASK;
    }
    let magnitude = (flush(bits) & !SIGN) >> FRACTION_SHIFT;
    let half = magnitude.saturating_sub(EXPONENT_DIFFERENCE);
    sign | if half < SMALLEST_NORMAL {
        0
    } else {
        half.min(INFINITY_HALF)
    }
}
