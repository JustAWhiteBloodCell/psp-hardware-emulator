//! Calculations with one or two numbers. See docs/hardware/vfpu.md#arithmetic.

use std::cmp::Ordering;

use crate::fpu::{
    arithmetic,
    float::{Computed, Format, Rounding, SIGN, is_nan, is_negative},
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

/// -1, 0 or 1, for the order that `minimum` and `maximum` use.
pub fn compare(s: u32, t: u32) -> u32 {
    match order(s).cmp(&order(t)) {
        Ordering::Less => ONE | SIGN,
        Ordering::Equal => 0,
        Ordering::Greater => ONE,
    }
}

/// A NaN has no relation to a number or to a different NaN.
pub fn relation(s: u32, t: u32) -> Option<Ordering> {
    let has_nan = is_nan(s) || is_nan(t);
    (!has_nan).then(|| order(s).cmp(&order(t)))
}

/// 1 or 0. The result for a NaN is 0.
pub fn is_greater_or_equal(s: u32, t: u32) -> u32 {
    one_if(relation(s, t).is_some_and(Ordering::is_ge))
}

/// 1 or 0. The result for a NaN is 0.
pub fn is_less(s: u32, t: u32) -> u32 {
    one_if(relation(s, t) == Some(Ordering::Less))
}

fn one_if(condition: bool) -> u32 {
    if condition { ONE } else { 0 }
}

/// -1, 0 or 1.
pub fn sign(bits: u32) -> u32 {
    if flush(bits) & !SIGN == 0 {
        0
    } else {
        ONE | bits & SIGN
    }
}
