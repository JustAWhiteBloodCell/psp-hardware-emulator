//! `vexp2` and `vlog2`. See docs/hardware/vfpu.md#positions.

use super::{
    segment::{look_up, parts, split, steps},
    tables,
};
use crate::{
    fpu::float::{INFINITY, SIGN, is_nan, is_negative, is_zero},
    vfpu::{
        exponent::{FRACTION, FRACTION_BITS},
        number::{NAN, ONE, flush},
    },
};

pub fn power(s: u32) -> u32 {
    /// The result is infinity or 0 for a number that is not smaller.
    const LIMIT: u32 = 0x4300_0000;
    let s = flush(s);
    if is_nan(s) {
        return NAN;
    }
    if is_zero(s) {
        return ONE;
    }
    if s & !SIGN >= LIMIT {
        return if is_negative(s) { 0 } else { INFINITY };
    }
    let steps = steps(s) as i32;
    let steps = if is_negative(s) { !steps } else { steps };
    look_up(&tables::vexp2::TABLE, steps as u32 & FRACTION)
        .times_power_of_2(steps >> FRACTION_BITS)
        .to_bits()
}

pub fn logarithm(s: u32) -> u32 {
    let s = flush(s);
    if is_zero(s) {
        return SIGN | INFINITY;
    }
    if is_negative(s) || is_nan(s) {
        return NAN;
    }
    if s == INFINITY {
        return INFINITY;
    }
    let (exponent, fraction) = parts(s);
    let lost_bits = match exponent {
        ..0 => 7,
        0 => 0,
        1.. => exponent.ilog2(),
    };
    let (segment, offset) = split(&tables::vlog2::TABLE, fraction);
    let segment = segment.with_integer(exponent, lost_bits);
    let sign = if exponent < 0 { SIGN } else { 0 };
    sign | segment.number(segment.sum(offset)).to_bits()
}
