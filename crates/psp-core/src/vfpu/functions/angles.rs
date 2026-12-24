//! `vsin`, `vcos` and `vasin`. Angles are in quarters of a circle.
//! See docs/hardware/vfpu.md#positions.

use super::{
    segment::{look_up, sign_of, steps},
    tables,
};
use crate::{
    fpu::float::{INFINITY, SIGN},
    vfpu::{
        exponent::{FRACTION, FRACTION_BITS, HIDDEN_BIT},
        number::{NAN, ONE, flush},
    },
};

pub fn sine(s: u32) -> u32 {
    let magnitude = flush(s) & !SIGN;
    if magnitude >= INFINITY {
        return sign_of(s) | NAN;
    }
    sign_of(s) ^ sine_of_steps(steps(magnitude))
}

pub fn cosine(s: u32) -> u32 {
    let magnitude = flush(s) & !SIGN;
    if magnitude >= INFINITY {
        return NAN;
    }
    // One quarter more. The bits after the number of the quarter have no effect.
    sine_of_steps(steps(magnitude).wrapping_add(HIDDEN_BIT))
}

pub fn arcsine(s: u32) -> u32 {
    let magnitude = flush(s) & !SIGN;
    let result = match magnitude {
        ..ONE => look_up(&tables::vasin::TABLE, steps(magnitude)).to_bits(),
        ONE => ONE,
        _ => NAN,
    };
    sign_of(s) | result
}

/// The table is for a cosine, so the odd quarters use it from its start.
fn sine_of_steps(steps: u32) -> u32 {
    let is_odd = steps & HIDDEN_BIT != 0;
    let sign = if steps >> (FRACTION_BITS + 1) & 1 != 0 {
        SIGN
    } else {
        0
    };
    let part = steps & FRACTION;
    let distance = if is_odd { part } else { HIDDEN_BIT - part };
    if distance == HIDDEN_BIT {
        return sign;
    }
    sign | look_up(&tables::vsin::TABLE, distance).to_bits()
}
