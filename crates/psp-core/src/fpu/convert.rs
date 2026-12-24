//! Conversions between numbers and integers. See docs/hardware/fpu.md#conversions.

use super::{
    control::Exceptions,
    float::{
        Computed, Finite, Format, Rounding, exact, is_infinite, is_nan, is_negative,
        shift_right_sticky,
    },
};

const LARGEST_INTEGER: u32 = i32::MAX as u32;
const SMALLEST_INTEGER: u32 = i32::MIN as u32;

pub fn to_integer(bits: u32, rounding: Rounding) -> Computed {
    if is_nan(bits) {
        return (LARGEST_INTEGER, Exceptions::INVALID);
    }
    if is_infinite(bits) {
        return out_of_range(is_negative(bits));
    }
    round_to_integer(Finite::unpack(bits), rounding)
}

/// The significand must have 24 bits or less.
pub fn round_to_integer(x: Finite, rounding: Rounding) -> Computed {
    // A larger exponent gives a magnitude of 2^32 or more, or the number is 0.
    if x.exponent > 8 {
        return out_of_range(x.negative);
    }
    // The two lowest bits are the half and all lower bits.
    let quarters = if x.exponent >= -2 {
        x.significand << (x.exponent + 2)
    } else {
        shift_right_sticky(x.significand, (-2 - x.exponent) as u32)
    };
    let (kept, remainder) = (quarters >> 2, quarters & 3);
    let up = rounding.increases(x.negative, kept & 1 == 1, remainder, 2);
    let magnitude = (kept + u64::from(up)) as i64;
    match i32::try_from(if x.negative { -magnitude } else { magnitude }) {
        Ok(integer) => (integer as u32, Exceptions::INEXACT.when(remainder != 0)),
        Err(_) => out_of_range(x.negative),
    }
}

fn out_of_range(negative: bool) -> Computed {
    let nearest = if negative {
        SMALLEST_INTEGER
    } else {
        LARGEST_INTEGER
    };
    (nearest, Exceptions::INVALID)
}

pub fn from_integer(integer: u32, format: Format) -> Computed {
    if integer == 0 {
        return exact(0);
    }
    Finite {
        negative: is_negative(integer),
        significand: u64::from((integer as i32).unsigned_abs()),
        exponent: 0,
    }
    .round(format)
}
