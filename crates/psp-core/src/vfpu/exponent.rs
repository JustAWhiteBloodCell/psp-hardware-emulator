//! Instructions that change or read only the exponent. See docs/hardware/vfpu.md#exponents.

use super::{Unknown, Vfpu, number, prefix::Prefixes, register::Size};
use crate::fpu::float::{INFINITY, SIGN, is_nan, is_zero};

pub const FRACTION_BITS: u32 = 23;
pub const FRACTION: u32 = (1 << FRACTION_BITS) - 1;
pub const HIDDEN_BIT: u32 = 1 << FRACTION_BITS;
pub const BIAS: u32 = 127;
pub const LARGEST_EXPONENT: u32 = 255;

fn exponent_of(bits: u32) -> u32 {
    bits >> FRACTION_BITS & LARGEST_EXPONENT
}

/// The exponent is 0 for zero and denormals, and 255 for infinity and NaN.
fn is_normal(bits: u32) -> bool {
    !matches!(exponent_of(bits), 0 | LARGEST_EXPONENT)
}

impl Vfpu {
    /// `vsbn`. T is an integer.
    pub(super) fn set_exponent(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        must_be_single(instruction)?;
        self.each_lane(instruction, prefixes, |number, exponent| {
            if !is_normal(number) {
                return number;
            }
            let exponent = exponent.wrapping_add(BIAS) & LARGEST_EXPONENT;
            number & (SIGN | FRACTION) | exponent << FRACTION_BITS
        });
        Ok(())
    }

    /// `vsbz`.
    pub(super) fn clear_exponent(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        must_be_single(instruction)?;
        self.each_lane_of_one(instruction, prefixes.s, prefixes.d, |number| {
            if is_zero(number::flush(number)) || is_nan(number) {
                return number;
            }
            number & FRACTION | number::ONE
        });
        Ok(())
    }

    /// `vlgb`.
    pub(super) fn read_exponent(
        &mut self,
        instruction: u32,
        prefixes: Prefixes,
    ) -> Result<(), Unknown> {
        must_be_single(instruction)?;
        self.each_lane_of_one(instruction, prefixes.s, prefixes.d, exponent_as_number);
        Ok(())
    }

    /// `vwbn`.
    pub(super) fn wrap(&mut self, instruction: u32, prefixes: Prefixes) -> Result<(), Unknown> {
        must_be_single(instruction)?;
        let exponent = instruction >> 16 & LARGEST_EXPONENT;
        self.each_lane_of_one(instruction, prefixes.s, prefixes.d, |number| {
            wrapped(number, exponent)
        });
        Ok(())
    }
}

fn must_be_single(instruction: u32) -> Result<(), Unknown> {
    if Size::of(instruction) == Size::Single {
        Ok(())
    } else {
        Err(Unknown)
    }
}

fn exponent_as_number(number: u32) -> u32 {
    match exponent_of(number) {
        0 => SIGN | INFINITY,
        LARGEST_EXPONENT => {
            let low_bits = number & 0x7F;
            number & SIGN | INFINITY | low_bits << 16
        }
        // This integer has 8 bits, so the conversion is exact.
        exponent => f32::from(exponent as i16 - BIAS as i16).to_bits(),
    }
}

fn wrapped(number: u32, exponent: u32) -> u32 {
    let new_exponent = exponent << FRACTION_BITS;
    if !is_normal(number) {
        return number | new_exponent;
    }
    let old_exponent = exponent_of(number);
    // The console uses only 4 bits of the distance.
    let distance = old_exponent.abs_diff(exponent) & 0xF;
    let significand = number & FRACTION | HIDDEN_BIT;
    let moved = if exponent > old_exponent {
        significand >> distance
    } else {
        significand << distance
    };
    number & SIGN | new_exponent | moved & FRACTION
}
