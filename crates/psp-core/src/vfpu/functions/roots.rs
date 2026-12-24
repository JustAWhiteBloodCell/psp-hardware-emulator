//! `vrcp`, `vsqrt` and `vrsq`. See docs/hardware/vfpu.md#positions.

use super::{
    segment::{Number, Table, look_up, parts, sign_of},
    tables,
};
use crate::{
    fpu::float::{INFINITY, SIGN, is_nan, is_negative, is_zero},
    vfpu::number::{NAN, flush},
};

pub fn reciprocal(s: u32) -> u32 {
    let sign = sign_of(s);
    match flush(s) & !SIGN {
        0 => sign | INFINITY,
        INFINITY => sign,
        _ if is_nan(s) => sign | NAN,
        magnitude => {
            let (exponent, fraction) = parts(magnitude);
            let result = look_up(&tables::vrcp::TABLE, fraction).times_power_of_2(-exponent);
            sign | result.to_bits()
        }
    }
}

pub fn square_root(s: u32) -> u32 {
    let s = flush(s);
    if is_zero(s) {
        return 0;
    }
    if is_negative(s) || is_nan(s) {
        return NAN;
    }
    if s == INFINITY {
        return INFINITY;
    }
    let (half, root) = root(&tables::vsqrt::TABLE, s);
    root.times_power_of_2(half).to_bits()
}

pub fn reciprocal_root(s: u32) -> u32 {
    let s = flush(s);
    if is_zero(s) {
        return sign_of(s) | INFINITY;
    }
    if is_negative(s) || is_nan(s) {
        return sign_of(s) | NAN;
    }
    if s == INFINITY {
        return 0;
    }
    let (half, root) = root(&tables::vrsq::TABLE, s);
    root.times_power_of_2(-half).to_bits()
}

/// One half of the exponent, and the function of the other part, which is from 1 to 4.
fn root(table: &Table, s: u32) -> (i32, Number) {
    let (exponent, fraction) = parts(s);
    let odd = exponent as u32 & 1;
    (exponent >> 1, look_up(table, odd << 22 | fraction >> 1))
}
