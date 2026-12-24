//! The parabolas of the tables. See docs/hardware/vfpu.md#tables.

use crate::{
    fpu::float::{INFINITY, SIGN},
    vfpu::exponent::{BIAS, FRACTION, FRACTION_BITS, HIDDEN_BIT, LARGEST_EXPONENT},
};

const OFFSET_BITS: u32 = 16;
const LOST_BITS: u32 = 17;
const START_BITS: u32 = 15;

pub type Table = [Segment; 128];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    start: i32,
    slope: i32,
    curve: i32,
    unit: i32,
}

pub const fn segment(start: i32, slope: i32, curve: i32, unit: i32) -> Segment {
    Segment {
        start,
        slope,
        curve,
        unit,
    }
}

/// `value` * 2^`exponent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Number {
    value: u32,
    exponent: i32,
}

/// The function at a position with 23 bits.
pub fn look_up(table: &Table, position: u32) -> Number {
    let (segment, offset) = split(table, position);
    segment.number(segment.sum(offset))
}

/// The segment of a position, and the offset in it.
pub fn split(table: &Table, position: u32) -> (Segment, u32) {
    let segment = table[(position >> OFFSET_BITS & 0x7F) as usize];
    (segment, position & ((1 << OFFSET_BITS) - 1))
}

impl Segment {
    /// The value before the last bits are lost.
    pub fn sum(self, offset: u32) -> i64 {
        let part = i64::from(offset >> 6);
        let bend = (part * (1024 - part)) >> 8;
        let curve = (i64::from(self.curve) * bend) >> 9;
        let start = (i64::from(self.start) + curve) << START_BITS;
        start + i64::from(self.slope) * i64::from(offset)
    }

    /// The result for a sum. It has no sign.
    pub fn number(self, sum: i64) -> Number {
        Number {
            value: (sum.unsigned_abs() >> LOST_BITS) as u32,
            exponent: self.unit,
        }
    }

    /// Adds an integer to the function, and removes some low bits of all numbers.
    #[must_use]
    pub fn with_integer(self, integer: i32, lost_bits: u32) -> Self {
        // The start has 2 bits more than the significand.
        let integer = integer << (2 - self.unit);
        Self {
            start: (self.start >> lost_bits) + (integer >> lost_bits),
            slope: self.slope >> lost_bits,
            curve: self.curve >> lost_bits,
            unit: self.unit + lost_bits as i32,
        }
    }
}

impl Number {
    #[must_use]
    pub fn times_power_of_2(self, exponent: i32) -> Self {
        Self {
            exponent: self.exponent + exponent,
            ..self
        }
    }

    /// The nearest smaller single-precision number. A number that is too small becomes 0.
    pub fn to_bits(self) -> u32 {
        let Some(highest_bit) = self.value.checked_ilog2() else {
            return 0;
        };
        let exponent = self.exponent + highest_bit as i32 + BIAS as i32;
        if exponent <= 0 {
            return 0;
        }
        if exponent >= LARGEST_EXPONENT as i32 {
            return INFINITY;
        }
        let significand = if highest_bit > FRACTION_BITS {
            self.value >> (highest_bit - FRACTION_BITS)
        } else {
            self.value << (FRACTION_BITS - highest_bit)
        };
        (exponent as u32) << FRACTION_BITS | significand & FRACTION
    }
}

pub fn sign_of(bits: u32) -> u32 {
    bits & SIGN
}

/// The exponent without its bias, and the fraction, of a normal number.
pub fn parts(bits: u32) -> (i32, u32) {
    let exponent = (bits >> FRACTION_BITS & LARGEST_EXPONENT) as i32 - BIAS as i32;
    (exponent, bits & FRACTION)
}

/// The low 32 bits of |number| * 2^23, rounded down.
/// See docs/hardware/vfpu.md#positions for the distance to the left.
pub fn steps(bits: u32) -> u32 {
    let (exponent, fraction) = parts(bits);
    let significand = fraction | HIDDEN_BIT;
    let distance = exponent.unsigned_abs();
    let moved = if exponent > 0 {
        significand.checked_shl((distance - 1) % 32 + 1)
    } else {
        significand.checked_shr(distance)
    };
    moved.unwrap_or(0)
}
