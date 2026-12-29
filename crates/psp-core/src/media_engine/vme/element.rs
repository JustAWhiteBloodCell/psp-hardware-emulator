//! What one element does with its inputs. See docs/hardware/vme.md#fields

use super::{fields::Word, guess::Guess};
use crate::fault::Fault;

const WORD_BITS: u32 = 24;
/// The shift, the rounding and the limit in the word of an element.
const ARITHMETIC: u32 = 0xFFF;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    Nothing,
    /// The back input with no change.
    Pass,
    /// The back input, shifted to the right by the second constant.
    ShiftByConstant,
    /// The largest magnitude of the back input.
    LargestMagnitude,
    Sum,
    Product,
    NegatedProduct,
    SumOfProducts,
    Guess(Guess),
}

impl Operation {
    fn has_front(self) -> bool {
        match self {
            Self::Nothing | Self::Pass | Self::ShiftByConstant | Self::LargestMagnitude => false,
            Self::Sum | Self::Product | Self::NegatedProduct | Self::SumOfProducts => true,
            Self::Guess(guess) => guess.has_front(),
        }
    }

    pub(super) fn accumulates(self) -> bool {
        match self {
            Self::Nothing
            | Self::Pass
            | Self::ShiftByConstant
            | Self::Sum
            | Self::Product
            | Self::NegatedProduct
            | Self::Guess(_) => false,
            Self::LargestMagnitude | Self::SumOfProducts => true,
        }
    }
}

/// Where an input comes from. The number is the buffer or the element.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Front(usize),
    Back(usize),
    /// The result of the same turn.
    Element(usize),
}

impl Source {
    fn front(word: Word) -> Result<Self, Fault> {
        let buffer = word.bits(28, 2) as usize;
        match word.bits(30, 2) {
            0 => Ok(Self::Front(buffer)),
            1 => Ok(Self::Back(buffer)),
            2 => Ok(Self::Element(2 * buffer + word.bits(27, 1) as usize)),
            _ => Err(word.fault("the source of the front input")),
        }
    }

    /// The program never uses the result of an odd element here.
    fn back(word: Word) -> Result<Self, Fault> {
        let buffer = word.bits(23, 2) as usize;
        match word.bits(25, 2) {
            1 => Ok(Self::Back(buffer)),
            2 => Ok(Self::Element(2 * buffer)),
            _ => Err(word.fault("a bit")),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Element {
    pub(super) operation: Operation,
    /// Nothing if the operation has only a back input.
    pub(super) front: Option<Source>,
    pub(super) back: Source,
    /// The number of bits, with the sign.
    pub(super) limit: Option<u32>,
    pub(super) rounds: bool,
    pub(super) shift: u32,
    /// Only `ShiftByConstant` uses it. For all other operations it is 0.
    pub(super) constant: u32,
}

impl Element {
    pub(super) const NOTHING: Self = Self {
        operation: Operation::Nothing,
        front: None,
        back: Source::Back(0),
        limit: None,
        rounds: false,
        shift: 0,
        constant: 0,
    };

    pub(super) fn has_arithmetic_of(&self, other: &Self) -> bool {
        let arithmetic = |element: &Self| (element.limit, element.rounds, element.shift);
        arithmetic(self) == arithmetic(other)
    }

    pub(super) fn new(word: Word, [first, second]: [Word; 2]) -> Result<Self, Fault> {
        first.require(u32::MAX, 0)?;
        if word.value == 0 {
            second.require(u32::MAX, 0)?;
            return Ok(Self::NOTHING);
        }
        word.require(0x0040_0000, 0)?;
        let back = Source::back(word)?;
        let limit = word.bits(7, 5);
        word.check(matches!(limit, 0 | 16 | 24), "the limit of a result")?;
        let operation = match word.bits(12, 10) {
            0x000 => Operation::Nothing,
            0x008 => Operation::Pass,
            0x020 => Operation::Sum,
            0x0AC => Operation::ShiftByConstant,
            0x10C => Operation::LargestMagnitude,
            0x200 => Operation::Product,
            0x208 => Operation::NegatedProduct,
            0x240 => Operation::SumOfProducts,
            code => {
                let guess = Guess::from_code(code).ok_or(word.fault("the operation"))?;
                word.require(ARITHMETIC, 0)?;
                Operation::Guess(guess)
            }
        };
        if operation == Operation::ShiftByConstant {
            second.check(second.value < WORD_BITS, "the constant of a shift")?;
            word.require(ARITHMETIC, 0)?;
        } else {
            second.require(u32::MAX, 0)?;
        }
        let front = if operation.has_front() {
            Some(Source::front(word)?)
        } else {
            word.require(0xC000_0000, 0)?;
            None
        };
        if !matches!(front, Some(Source::Element(_))) {
            word.require(0x0800_0000, 0)?;
        }
        Ok(Self {
            operation,
            front,
            back,
            limit: (limit != 0).then_some(limit),
            rounds: word.bit(6),
            shift: word.bits(0, 6),
            constant: second.value,
        })
    }
}
