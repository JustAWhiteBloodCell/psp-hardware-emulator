//! Addition, multiplication, division and square root. See docs/hardware/fpu.md#arithmetic.

use super::{
    control::Exceptions,
    float::{
        Computed, Finite, Format, INFINITY, Rounding, SIGN, exact, invalid, is_infinite,
        is_negative, is_zero, nan_result, shift_right_sticky,
    },
};

pub fn add(a: u32, b: u32, format: Format) -> Computed {
    nan_result(&[a, b]).unwrap_or_else(|| add_numbers(a, b, format))
}

pub fn subtract(a: u32, b: u32, format: Format) -> Computed {
    nan_result(&[a, b]).unwrap_or_else(|| add_numbers(a, b ^ SIGN, format))
}

fn add_numbers(a: u32, b: u32, format: Format) -> Computed {
    match (is_infinite(a), is_infinite(b)) {
        (true, true) if a != b => return invalid(),
        (true, _) => return exact(a),
        (_, true) => return exact(b),
        _ => {}
    }
    match (is_zero(a), is_zero(b)) {
        (true, true) if a == b => exact(a),
        (true, true) => exact(zero_from_difference(format)),
        // The flush bit has no effect here. See docs/hardware/fpu.md#denormal-results.
        (true, false) => exact(b),
        (false, true) => exact(a),
        (false, false) => add_finite(Finite::unpack(a), Finite::unpack(b), format),
    }
}

fn zero_from_difference(format: Format) -> u32 {
    if format.rounding == Rounding::Down {
        SIGN
    } else {
        0
    }
}

fn add_finite(a: Finite, b: Finite, format: Format) -> Computed {
    // These bits keep the smaller operand accurate when it moves to the right.
    const GUARD_BITS: i32 = 32;
    let (large, small) = if a.exponent >= b.exponent {
        (a, b)
    } else {
        (b, a)
    };
    let distance = (large.exponent - small.exponent) as u32;
    let x = large.significand << GUARD_BITS;
    let y = shift_right_sticky(small.significand << GUARD_BITS, distance);
    let exponent = large.exponent - GUARD_BITS;
    if large.negative == small.negative {
        let sum = Finite {
            negative: large.negative,
            significand: x + y,
            exponent,
        };
        return sum.round(format);
    }
    if x == y {
        return exact(zero_from_difference(format));
    }
    let negative = if x > y {
        large.negative
    } else {
        small.negative
    };
    Finite {
        negative,
        significand: x.abs_diff(y),
        exponent,
    }
    .round(format)
}

pub fn multiply(a: u32, b: u32, format: Format) -> Computed {
    if let Some(nan) = nan_result(&[a, b]) {
        return nan;
    }
    let sign = (a ^ b) & SIGN;
    let has_zero = is_zero(a) || is_zero(b);
    if is_infinite(a) || is_infinite(b) {
        return if has_zero {
            invalid()
        } else {
            exact(sign | INFINITY)
        };
    }
    if has_zero {
        return exact(sign);
    }
    let (x, y) = (Finite::unpack(a), Finite::unpack(b));
    Finite {
        negative: sign != 0,
        significand: x.significand * y.significand,
        exponent: x.exponent + y.exponent,
    }
    .round(format)
}

pub fn divide(a: u32, b: u32, format: Format) -> Computed {
    if let Some(nan) = nan_result(&[a, b]) {
        return nan;
    }
    let sign = (a ^ b) & SIGN;
    match (is_infinite(a), is_infinite(b)) {
        (true, true) => return invalid(),
        (true, false) => return exact(sign | INFINITY),
        (false, true) => return exact(sign),
        _ => {}
    }
    match (is_zero(a), is_zero(b)) {
        (true, true) => invalid(),
        (true, false) => exact(sign),
        (false, true) => (sign | INFINITY, Exceptions::DIVIDE_BY_ZERO),
        (false, false) => divide_finite(Finite::unpack(a), Finite::unpack(b), format),
    }
}

fn divide_finite(a: Finite, b: Finite, format: Format) -> Computed {
    const QUOTIENT_BITS: i32 = 38;
    let (x, y) = (a.normalized(), b.normalized());
    let dividend = x.significand << QUOTIENT_BITS;
    let sticky = u64::from(!dividend.is_multiple_of(y.significand));
    Finite {
        negative: a.negative != b.negative,
        significand: (dividend / y.significand) | sticky,
        exponent: x.exponent - y.exponent - QUOTIENT_BITS,
    }
    .round(format)
}

pub fn square_root(a: u32, format: Format) -> Computed {
    if let Some(nan) = nan_result(&[a]) {
        return nan;
    }
    if is_zero(a) {
        return exact(a);
    }
    if is_negative(a) {
        return invalid();
    }
    if is_infinite(a) {
        return exact(a);
    }
    let x = Finite::unpack(a).normalized();
    // The shift gives the root 31 bits or more, and makes the exponent even.
    let shift = if x.exponent % 2 == 0 { 38 } else { 39 };
    let square = x.significand << shift;
    let root = square.isqrt();
    Finite {
        negative: false,
        significand: root | u64::from(root * root != square),
        exponent: (x.exponent - shift) / 2,
    }
    .round(format)
}
