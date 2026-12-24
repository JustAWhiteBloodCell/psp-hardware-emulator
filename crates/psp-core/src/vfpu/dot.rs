//! The sum of four products, which most instructions with sums use.
//! See docs/hardware/vfpu.md#dot-product.

use super::number::{FORMAT, NAN, flush};
use crate::fpu::float::{Finite, INFINITY, SIGN, is_infinite, is_nan, is_zero, shift_right_sticky};

/// A product keeps this number of bits after its 23 fraction bits.
const EXTRA_BITS: u32 = 2;
const FRACTION_BITS: u32 = 23;
const LOST_BITS: u32 = FRACTION_BITS - EXTRA_BITS;

pub fn dot(s: [u32; 4], t: [u32; 4]) -> u32 {
    let (s, t) = (s.map(flush), t.map(flush));
    special(s, t).unwrap_or_else(|| sum(s, t))
}

/// The result if an operand is infinity or NaN.
fn special(s: [u32; 4], t: [u32; 4]) -> Option<u32> {
    let mut infinity = None;
    for (s, t) in s.into_iter().zip(t) {
        if is_nan(s) || is_nan(t) {
            return Some(NAN);
        }
        if !is_infinite(s) && !is_infinite(t) {
            continue;
        }
        let term = INFINITY | (s ^ t) & SIGN;
        if is_zero(s) || is_zero(t) || infinity.is_some_and(|other| other != term) {
            return Some(NAN);
        }
        infinity = Some(term);
    }
    infinity
}

fn sum(s: [u32; 4], t: [u32; 4]) -> u32 {
    let products: [_; 4] = std::array::from_fn(|lane| product(s[lane], t[lane]));
    let exponents = products.iter().flatten().map(|term| term.exponent);
    let Some(exponent) = exponents.max() else {
        return 0;
    };
    let sum: i64 = products
        .iter()
        .flatten()
        .map(|term| aligned(term, exponent))
        .sum();
    let negative = sum < 0;
    let significand = sum.unsigned_abs() >> EXTRA_BITS;
    if significand == 0 {
        return if negative { SIGN } else { 0 };
    }
    let result = Finite {
        negative,
        significand,
        exponent: exponent + EXTRA_BITS as i32,
    };
    result.round(FORMAT).0
}

/// No value if the product is zero.
fn product(s: u32, t: u32) -> Option<Finite> {
    if is_zero(s) || is_zero(t) {
        return None;
    }
    let (s, t) = (Finite::unpack(s), Finite::unpack(t));
    Some(Finite {
        negative: s.negative != t.negative,
        significand: shift_right_sticky(s.significand * t.significand, LOST_BITS),
        exponent: s.exponent + t.exponent + LOST_BITS as i32,
    })
}

/// Unlike the product, this step loses the low bits without a record.
fn aligned(term: &Finite, exponent: i32) -> i64 {
    let distance = exponent.abs_diff(term.exponent).min(63);
    let magnitude = (term.significand >> distance) as i64;
    if term.negative { -magnitude } else { magnitude }
}
