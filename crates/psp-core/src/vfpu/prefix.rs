//! The changes to the operands and to the result. See docs/hardware/vfpu.md#prefixes.

use super::{Unknown, register::Size};
use crate::saved_state::{Section, StateError, Value};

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

/// The numbers are positions in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Constant {
    Zero = 0,
    One = 1,
    Half = 3,
    Third = 5,
    Quarter = 6,
}

/// What a lane of an operand is, before the calculation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Constant(u32),
    /// The bits of `mask` stay, and then the bits of `sign` change.
    Register {
        lane: usize,
        mask: u32,
        sign: u32,
    },
}

/// A set of lanes has one bit for each lane.
pub const ALL_LANES: u32 = 0xF;

/// Changes an operand. The control registers 128 and 129 contain it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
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

    /// The first lanes always use these lanes of the register.
    #[must_use]
    pub fn with_lanes<const N: usize>(self, selected: [u32; N]) -> Self {
        let bits = (0..).zip(selected).fold(self.0, |bits, (lane, selected)| {
            bits & !(3 << (lane * 2)) | selected << (lane * 2)
        });
        Self(bits)
    }

    /// The other bits of the program stay, so it can change the sign, or 1 to 1/3.
    #[must_use]
    pub fn with_constant(self, lanes: u32, constant: Constant) -> Self {
        let (selected, second_half) = (constant as u32 & 3, constant as u32 >> 2);
        let bits = (0..4)
            .filter(|lane| lanes >> lane & 1 != 0)
            .fold(self.0, |bits, lane| {
                bits & !(3 << (lane * 2)) | selected << (lane * 2) | second_half << (8 + lane)
            });
        Self(bits | lanes << 12)
    }

    #[must_use]
    pub fn with_absolute(self, lanes: u32) -> Self {
        Self(self.0 | lanes << 8)
    }

    #[must_use]
    pub fn with_negative(self, lanes: u32) -> Self {
        Self(self.0 | lanes << 16)
    }

    /// A lane has no value if it uses a lane that the vector does not have.
    pub fn select(self, values: [u32; 4], size: Size) -> [Option<u32>; 4] {
        std::array::from_fn(|lane| self.lane(lane, &values[..size.lanes()]))
    }

    /// Stops if a lane of the vector has no value.
    pub fn apply(self, values: [u32; 4], size: Size) -> Result<[u32; 4], Unknown> {
        let selected = self.select(values, size);
        if selected[..size.lanes()].contains(&None) {
            return Err(Unknown);
        }
        Ok(selected.map(Option::unwrap_or_default))
    }

    /// It only selects different lanes of the register, or changes their signs.
    pub fn is_order_or_sign(self) -> bool {
        const ABSOLUTE_AND_CONSTANT: u32 = 0xFF << 8;
        self.0 & ABSOLUTE_AND_CONSTANT == 0
    }

    fn uses_register(self, lane: usize) -> bool {
        self.0 >> (12 + lane) & 1 == 0
    }

    /// The effect of the prefix on this lane.
    pub fn origin(self, lane: usize) -> Origin {
        let selected = (self.0 >> (lane * 2) & 3) as usize;
        let flag = |first_bit| self.0 >> (first_bit + lane) & 1 != 0;
        let (absolute, constant, negative) = (flag(8), flag(12), flag(16));
        let sign = if negative { SIGN } else { 0 };
        if constant {
            return Origin::Constant(CONSTANTS[selected + if absolute { 4 } else { 0 }] ^ sign);
        }
        Origin::Register {
            lane: selected,
            mask: if absolute { !SIGN } else { !0 },
            sign,
        }
    }

    fn lane(self, lane: usize, values: &[u32]) -> Option<u32> {
        match self.origin(lane) {
            Origin::Constant(value) => Some(value),
            Origin::Register { lane, mask, sign } => Some(values.get(lane)? & mask ^ sign),
        }
    }
}

/// The numbers are those of the prefix bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    From0 = 1,
    FromMinus1 = 3,
}

/// Changes a result. The control register 130 contains it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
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

    /// Replaces the limits of the program.
    #[must_use]
    pub fn with_limit(self, limit: Limit) -> Self {
        const LIMIT_BITS: u32 = 0xFF;
        Self(self.0 & !LIMIT_BITS | (limit as u32 * 0x55))
    }

    /// The lane of the register does not change.
    pub fn is_kept(self, lane: usize) -> bool {
        self.0 >> (8 + lane) & 1 != 0
    }

    /// `Limit` has the numbers of the limits. The other numbers have no effect.
    pub fn limit_number(self, lane: usize) -> u32 {
        self.0 >> (lane * 2) & 3
    }

    pub fn apply_to_single(self, value: u32) -> Option<u32> {
        self.apply([value, 0, 0, 0])[0]
    }

    /// A lane without a value keeps its old value in the register.
    pub fn apply(self, values: [u32; 4]) -> [Option<u32>; 4] {
        std::array::from_fn(|lane| {
            (!self.is_kept(lane)).then(|| limit(values[lane], self.limit_number(lane)))
        })
    }
}

fn limit(bits: u32, limit_type: u32) -> u32 {
    const FROM_0: u32 = Limit::From0 as u32;
    const FROM_MINUS_1: u32 = Limit::FromMinus1 as u32;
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
    /// Only one step of some instructions uses the prefixes.
    /// See docs/hardware/vfpu.md#instructions-with-more-than-one-step.
    #[must_use]
    pub fn only_if(self, uses_prefixes: bool) -> Self {
        if uses_prefixes { self } else { Self::default() }
    }

    /// The operands for `dot`, which uses four lanes for each size. A lane without a value is 0.
    /// See docs/hardware/vfpu.md#lanes-outside-the-vector.
    pub fn select_for_dot(
        self,
        s: [u32; 4],
        t: [u32; 4],
        size: Size,
    ) -> Result<([u32; 4], [u32; 4]), Unknown> {
        let s = self.s.select(s, size).map(Option::unwrap_or_default);
        let t = self.t.select(t, size).map(Option::unwrap_or_default);
        for lane in size.lanes()..4 {
            let uses_register = self.s.uses_register(lane) || self.t.uses_register(lane);
            if uses_register && s[lane] != 0 && t[lane] != 0 {
                return Err(Unknown);
            }
        }
        Ok((s, t))
    }

    /// For an instruction whose use of the prefixes we do not know.
    pub fn must_have_no_effect(self) -> Result<(), Unknown> {
        self.sources_must_have_no_effect()?;
        if self.d == Destination::NO_EFFECT {
            Ok(())
        } else {
            Err(Unknown)
        }
    }

    pub fn sources_must_have_no_effect(self) -> Result<(), Unknown> {
        if (self.s, self.t) == (Source::NO_EFFECT, Source::NO_EFFECT) {
            Ok(())
        } else {
            Err(Unknown)
        }
    }
}

impl Value for Prefixes {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { s, t, d } = self;
        section.value(s)?;
        section.value(t)?;
        section.value(d)
    }
}

impl Value for Source {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self(bits) = self;
        section.value(bits)?;
        section.check(*bits & !Self::BITS == 0, "a VFPU prefix")
    }
}

impl Value for Destination {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self(bits) = self;
        section.value(bits)?;
        section.check(*bits & !Self::BITS == 0, "a VFPU prefix")
    }
}
