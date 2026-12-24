//! Instructions that change or read only the exponent. See docs/hardware/vfpu.md#exponents.

use super::{
    Unknown, Vfpu, number,
    prefix::Prefixes,
    register::{Size, Vector},
};
use crate::fpu::float::{SIGN, is_nan, is_zero};

const FRACTION_BITS: u32 = 23;
const FRACTION: u32 = (1 << FRACTION_BITS) - 1;
const HIDDEN_BIT: u32 = 1 << FRACTION_BITS;
const BIAS: u32 = 127;
const LARGEST_EXPONENT: u32 = 255;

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
            number & (SIGN | FRACTION) | number::ONE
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
        let [operand, ..] = self.read(Vector::new(instruction >> 8, Size::Single));
        let [operand, ..] = prefixes.s.select([operand, 0, 0, 0], Size::Single);
        if !operand.is_none_or(is_normal) {
            return Err(Unknown);
        }
        self.each_lane_of_one(instruction, prefixes.s, prefixes.d, |number| {
            // This integer has 8 bits, so the conversion is exact.
            let exponent = exponent_of(number) as i16 - BIAS as i16;
            f32::from(exponent).to_bits()
        });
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
