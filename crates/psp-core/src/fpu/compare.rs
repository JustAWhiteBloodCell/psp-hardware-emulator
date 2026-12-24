//! The 16 comparisons. See docs/hardware/fpu.md#comparisons.

use super::{
    control::Exceptions,
    float::{SIGN, is_nan, is_negative, is_signaling, is_zero},
};

const UNORDERED: u32 = 1 << 0;
const EQUAL: u32 = 1 << 1;
const LESS: u32 = 1 << 2;
const REPORTS_QUIET_NAN: u32 = 1 << 3;

/// Bits 0 to 2 of `predicate` select the relations that make the condition true.
pub fn compare(a: u32, b: u32, predicate: u32) -> (bool, Exceptions) {
    let relation = relation(a, b);
    let reports_all = predicate & REPORTS_QUIET_NAN != 0;
    let invalid = relation == UNORDERED && (reports_all || is_signaling(a) || is_signaling(b));
    (predicate & relation != 0, Exceptions::INVALID.when(invalid))
}

/// Returns 0 if `a` is greater than `b`.
fn relation(a: u32, b: u32) -> u32 {
    if is_nan(a) || is_nan(b) {
        UNORDERED
    } else if a == b || is_zero(a) && is_zero(b) {
        EQUAL
    } else if sort_key(a) < sort_key(b) {
        LESS
    } else {
        0
    }
}

fn sort_key(bits: u32) -> i32 {
    let magnitude = (bits & !SIGN) as i32;
    if is_negative(bits) {
        -magnitude
    } else {
        magnitude
    }
}
