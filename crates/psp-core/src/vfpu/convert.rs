//! Conversions between numbers and integers. See docs/hardware/vfpu.md#conversions.

use super::{
    Vfpu,
    number::{FORMAT, flush},
    prefix::Prefixes,
};
use crate::fpu::{
    convert::{round_to_integer, to_integer},
    float::{Finite, Rounding, is_infinite, is_nan, is_negative, is_zero},
};

impl Vfpu {
    /// `vf2in`, `vf2iz`, `vf2iu` and `vf2id`.
    pub(super) fn convert_to_integers(&mut self, instruction: u32, prefixes: Prefixes) {
        let rounding = match instruction >> 21 & 3 {
            0 => Rounding::Nearest,
            1 => Rounding::Zero,
            2 => Rounding::Up,
            _ => Rounding::Down,
        };
        let scale = scale_of(instruction);
        self.each_lane_of_one(instruction, prefixes.s, prefixes.d, |number| {
            scaled_integer(number, scale, rounding)
        });
    }

    /// `vi2f`.
    pub(super) fn convert_from_integers(&mut self, instruction: u32, prefixes: Prefixes) {
        let scale = scale_of(instruction);
        self.each_lane_of_one(instruction, prefixes.s, prefixes.d, |integer| {
            scaled_number(integer, scale)
        });
    }
}

fn scale_of(instruction: u32) -> i32 {
    (instruction >> 16 & 0x1F) as i32
}

/// `number * 2^scale`
fn scaled_integer(number: u32, scale: i32, rounding: Rounding) -> u32 {
    let number = flush(number);
    if is_nan(number) || is_infinite(number) || is_zero(number) {
        return to_integer(number, rounding).0;
    }
    let mut scaled = Finite::unpack(number);
    scaled.exponent += scale;
    round_to_integer(scaled, rounding).0
}

/// `integer / 2^scale`
fn scaled_number(integer: u32, scale: i32) -> u32 {
    if integer == 0 {
        return 0;
    }
    let scaled = Finite {
        negative: is_negative(integer),
        significand: u64::from((integer as i32).unsigned_abs()),
        exponent: -scale,
    };
    scaled.round(FORMAT).0
}
