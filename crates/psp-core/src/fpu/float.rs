//! Single-precision numbers and their rounding, with integer arithmetic only.
//! Thus the host does not have an effect on a result.

use super::control::Exceptions;

pub const SIGN: u32 = 1 << 31;
pub const INFINITY: u32 = 0x7F80_0000;
pub const DEFAULT_NAN: u32 = 0x7FC0_0000;
const QUIET_BIT: u32 = 1 << 22;
const LARGEST: u32 = 0x7F7F_FFFF;
const FRACTION_BITS: u32 = 23;
const HIDDEN_BIT: u32 = 1 << FRACTION_BITS;
/// The exponent of the lowest bit of a denormal.
const LOWEST_EXPONENT: i32 = -149;
const SMALLEST_NORMAL_EXPONENT: i32 = -126;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    Nearest,
    Zero,
    Up,
    Down,
}

impl Rounding {
    /// Tells if the kept bits must increase by 1. `remainder` and `half` have the same unit.
    pub fn increases(self, negative: bool, odd: bool, remainder: u64, half: u64) -> bool {
        match self {
            Self::Nearest => remainder > half || remainder == half && odd,
            Self::Zero => false,
            Self::Up => remainder != 0 && !negative,
            Self::Down => remainder != 0 && negative,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Format {
    pub rounding: Rounding,
    pub flush: bool,
    pub underflow_enabled: bool,
}

/// The bits of a result and its exceptions.
pub type Computed = (u32, Exceptions);

/// A number that is not zero, infinity or NaN. Its value is `significand * 2^exponent`.
#[derive(Clone, Copy)]
pub struct Finite {
    pub negative: bool,
    pub significand: u64,
    pub exponent: i32,
}

pub fn is_nan(bits: u32) -> bool {
    bits & !SIGN > INFINITY
}

/// See docs/hardware/fpu.md#nan
pub fn is_signaling(bits: u32) -> bool {
    is_nan(bits) && bits & QUIET_BIT == 0
}

pub fn is_infinite(bits: u32) -> bool {
    bits & !SIGN == INFINITY
}

pub fn is_zero(bits: u32) -> bool {
    bits & !SIGN == 0
}

pub fn is_negative(bits: u32) -> bool {
    bits & SIGN != 0
}

pub fn exact(bits: u32) -> Computed {
    (bits, Exceptions::NONE)
}

pub fn invalid() -> Computed {
    (DEFAULT_NAN, Exceptions::INVALID)
}

/// See docs/hardware/fpu.md#nan
pub fn nan_result(operands: &[u32]) -> Option<Computed> {
    let nan = operands.iter().find(|bits| is_nan(**bits))?;
    let has_signaling = operands.iter().any(|bits| is_signaling(*bits));
    Some((nan | QUIET_BIT, Exceptions::INVALID.when(has_signaling)))
}

/// Moves bits to the right. The lowest bit records the lost bits.
pub fn shift_right_sticky(value: u64, shift: u32) -> u64 {
    if shift >= 64 {
        return u64::from(value != 0);
    }
    let kept = value >> shift;
    kept | u64::from(kept << shift != value)
}

impl Finite {
    pub fn unpack(bits: u32) -> Self {
        let biased = (bits >> FRACTION_BITS & 0xFF) as i32;
        let fraction = bits & (HIDDEN_BIT - 1);
        let hidden = if biased == 0 { 0 } else { HIDDEN_BIT };
        Self {
            negative: is_negative(bits),
            significand: u64::from(fraction | hidden),
            exponent: biased.max(1) - 1 + LOWEST_EXPONENT,
        }
    }

    /// Gives a denormal the same number of significand bits as a normal number.
    pub fn normalized(self) -> Self {
        let shift = self.significand.leading_zeros() - (63 - FRACTION_BITS);
        Self {
            significand: self.significand << shift,
            exponent: self.exponent - shift as i32,
            ..self
        }
    }

    fn top_exponent(self) -> i32 {
        63 - self.significand.leading_zeros() as i32 + self.exponent
    }

    /// The significand must have 26 bits or more if a sticky bit is in it.
    pub fn round(self, format: Format) -> Computed {
        let sign = if self.negative { SIGN } else { 0 };
        let tiny = self.is_tiny(format.rounding);
        if tiny && format.flush {
            return (sign, Exceptions::UNDERFLOW.and(Exceptions::INEXACT));
        }
        let exponent = (self.top_exponent() - FRACTION_BITS as i32).max(LOWEST_EXPONENT);
        let (kept, inexact) = self.significand_at(exponent, format.rounding);
        // A carry from the significand correctly increases the exponent field.
        let magnitude = (((exponent - LOWEST_EXPONENT) as u32) << FRACTION_BITS) + kept;
        if magnitude >= INFINITY {
            return overflow(self.negative, format.rounding);
        }
        let underflow = tiny && (inexact || format.underflow_enabled);
        let exceptions = Exceptions::INEXACT
            .when(inexact)
            .and(Exceptions::UNDERFLOW.when(underflow));
        (sign | magnitude, exceptions)
    }

    /// Rounds to 24 bits with no exponent limit. See docs/hardware/fpu.md#denormal-results.
    fn is_tiny(self, rounding: Rounding) -> bool {
        let top = self.top_exponent();
        if top >= SMALLEST_NORMAL_EXPONENT {
            return false;
        }
        let (kept, _) = self.significand_at(top - FRACTION_BITS as i32, rounding);
        let carry = i32::from(kept == HIDDEN_BIT << 1);
        top + carry < SMALLEST_NORMAL_EXPONENT
    }

    fn significand_at(self, exponent: i32, rounding: Rounding) -> (u32, bool) {
        if exponent <= self.exponent {
            return (
                (self.significand << (self.exponent - exponent)) as u32,
                false,
            );
        }
        // Two more bits are sufficient: the half and all lower bits.
        let shift = (exponent - self.exponent) as u32;
        let with_two_more_bits = if shift >= 2 {
            shift_right_sticky(self.significand, shift - 2)
        } else {
            self.significand << 1
        };
        let kept = with_two_more_bits >> 2;
        let remainder = with_two_more_bits & 3;
        let up = rounding.increases(self.negative, kept & 1 == 1, remainder, 2);
        ((kept + u64::from(up)) as u32, remainder != 0)
    }
}

fn overflow(negative: bool, rounding: Rounding) -> Computed {
    let to_infinity = match rounding {
        Rounding::Nearest => true,
        Rounding::Zero => false,
        Rounding::Up => !negative,
        Rounding::Down => negative,
    };
    let magnitude = if to_infinity { INFINITY } else { LARGEST };
    let sign = if negative { SIGN } else { 0 };
    let exceptions = Exceptions::OVERFLOW.and(Exceptions::INEXACT);
    (sign | magnitude, exceptions)
}
