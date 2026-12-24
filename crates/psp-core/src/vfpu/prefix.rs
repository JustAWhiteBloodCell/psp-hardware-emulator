//! The changes to the operands and to the result. See docs/hardware/vfpu.md#prefixes.

use super::{Unknown, register::Size};

const SIGN: u32 = 1 << 31;
const ONE: u32 = 0x3F80_0000;
const INFINITY: u32 = 0x7F80_0000;

/// 0, 1, 2, 1/2, 3, 1/3, 1/4 and 1/6
const CONSTANTS: [u32; 8] = [
    0,
    ONE,
    0x4000_0000,
    0x3F00_0000,
    0x4040_0000,
    0x3EAA_AAAB,
    0x3E80_0000,
    0x3E2A_AAAB,
];

/// Changes an operand. The control registers 128 and 129 contain it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source(u32);

impl Source {
    const BITS: u32 = 0x000F_FFFF;
    pub const NO_EFFECT: Self = Self(0xE4);

    pub fn new(bits: u32) -> Self {
        Self(bits & Self::BITS)
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    /// Stops if a lane uses a lane that the vector does not have.
    pub fn apply(self, values: [u32; 4], size: Size) -> Result<[u32; 4], Unknown> {
        let mut result = [0; 4];
        for (lane, value) in result.iter_mut().enumerate().take(size.lanes()) {
            *value = self.lane(lane, &values[..size.lanes()]).ok_or(Unknown)?;
        }
        Ok(result)
    }

    fn lane(self, lane: usize, values: &[u32]) -> Option<u32> {
        let selected = (self.0 >> (lane * 2) & 3) as usize;
        let flag = |first_bit| self.0 >> (first_bit + lane) & 1 != 0;
        let (absolute, constant, negative) = (flag(8), flag(12), flag(16));
        let value = if constant {
            CONSTANTS[selected + if absolute { 4 } else { 0 }]
        } else {
            values.get(selected)? & if absolute { !SIGN } else { !0 }
        };
        Some(value ^ if negative { SIGN } else { 0 })
    }
}

/// Changes a result. The control register 130 contains it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Destination(u32);

impl Destination {
    const BITS: u32 = 0xFFF;
    pub const NO_EFFECT: Self = Self(0);

    pub fn new(bits: u32) -> Self {
        Self(bits & Self::BITS)
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    /// A lane without a value keeps its old value in the register.
    pub fn apply(self, values: [u32; 4]) -> [Option<u32>; 4] {
        std::array::from_fn(|lane| {
            let is_kept = self.0 >> (8 + lane) & 1 != 0;
            (!is_kept).then(|| limit(values[lane], self.0 >> (lane * 2) & 3))
        })
    }
}

fn limit(bits: u32, limit_type: u32) -> u32 {
    const FROM_0: u32 = 1;
    const FROM_MINUS_1: u32 = 3;
    let magnitude = bits & !SIGN;
    let is_nan = magnitude > INFINITY;
    match limit_type {
        _ if is_nan => bits,
        FROM_0 if bits & SIGN != 0 => 0,
        FROM_0 | FROM_MINUS_1 => bits & SIGN | magnitude.min(ONE),
        _ => bits,
    }
}

/// The prefixes that the next vector instruction uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefixes {
    pub s: Source,
    pub t: Source,
    pub d: Destination,
}

impl Default for Prefixes {
    fn default() -> Self {
        Self {
            s: Source::NO_EFFECT,
            t: Source::NO_EFFECT,
            d: Destination::NO_EFFECT,
        }
    }
}

impl Prefixes {
    /// For an instruction whose use of the prefixes we do not know.
    pub fn must_have_no_effect(self) -> Result<(), Unknown> {
        if self == Self::default() {
            Ok(())
        } else {
            Err(Unknown)
        }
    }
}
